//! The XML of a document part, as small trees.
//!
//! Names are read without their prefix: Word writes the same document with one of two
//! sets of namespaces, and nothing here depends on them. No entity but the five of XML
//! is known and a document type is refused, so a file cannot grow while it is read.

use super::super::ImportError;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::io::{self, BufRead};

/// Elements inside each other. Word stays far below, and the trees are walked by
/// functions that call themselves.
const DEEPEST: usize = 128;
/// Attributes of one element. Each is compared with the others.
const MOST_ATTRIBUTES: usize = 256;
/// Nodes of one tree: a paragraph or a table.
const LARGEST_TREE: usize = 1 << 21;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::import) enum Node {
    Element(Element),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::import) struct Element {
    pub(in crate::import) name: String,
    attributes: Vec<(String, String)>,
    pub(in crate::import) children: Vec<Node>,
}

impl Element {
    pub(in crate::import) fn attribute(&self, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    /// The attribute `val`, which most properties of Word have.
    pub(in crate::import) fn val(&self) -> Option<&str> {
        self.attribute("val")
    }

    pub(in crate::import) fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|child| match child {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub(in crate::import) fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|child| child.name == name)
    }

    /// Whether an element called `name` is anywhere inside.
    pub(in crate::import) fn holds(&self, name: &str) -> bool {
        self.elements()
            .any(|child| child.name == name || child.holds(name))
    }

    /// The text directly in the element.
    pub(in crate::import) fn text(&self) -> String {
        let texts = self.children.iter().map(|child| match child {
            Node::Text(text) => text.as_str(),
            Node::Element(_) => "",
        });
        texts.collect()
    }
}

fn element(start: &BytesStart) -> Result<Element, ImportError> {
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        if attributes.len() >= MOST_ATTRIBUTES {
            return Err(ImportError::TooLarge);
        }
        let attribute = attribute.map_err(|_| ImportError::Damaged)?;
        let value = attribute.normalized_value(XmlVersion::Implicit1_0);
        let value = value.map_err(|_| ImportError::Damaged)?.into_owned();
        attributes.push((attribute.key.local_name().as_ref().to_owned(), value));
    }
    Ok(Element {
        name: start.local_name().as_ref().to_owned(),
        attributes,
        children: Vec::new(),
    })
}

/// Gives `each` the elements directly inside the first element called `parent`, or
/// inside the root when `parent` is `None`, one tree at a time.
///
/// # Errors
/// [`ImportError::Damaged`] for XML that is not well formed or has a document type,
/// [`ImportError::TooLarge`] for a tree past the limits, [`ImportError::Io`], and the
/// errors of `each`.
pub(in crate::import) fn for_each_child(
    input: impl BufRead,
    parent: Option<&str>,
    mut each: impl FnMut(Element) -> Result<(), ImportError>,
) -> Result<(), ImportError> {
    let mut reader = Reader::from_reader(input);
    reader.config_mut().expand_empty_elements = true;
    let mut buffer = Vec::new();
    // The elements open around the parent, then the open ones of the tree being read.
    let mut around = 0;
    let mut is_inside = false;
    let mut open: Vec<Element> = Vec::new();
    let mut nodes = 0;
    loop {
        buffer.clear();
        let event = match reader.read_event_into(&mut buffer) {
            Ok(event) => event,
            Err(quick_xml::Error::Io(error)) => {
                return Err(match std::sync::Arc::try_unwrap(error) {
                    Ok(error) => super::package::read_error(error),
                    Err(_) => ImportError::Damaged,
                });
            }
            Err(_) => return Err(ImportError::Damaged),
        };
        let text = match event {
            Event::Start(start) if is_inside => {
                nodes += 1;
                if open.len() >= DEEPEST || nodes > LARGEST_TREE {
                    return Err(ImportError::TooLarge);
                }
                open.push(element(&start)?);
                continue;
            }
            Event::Start(start) => {
                around += 1;
                is_inside = match parent {
                    Some(parent) => start.local_name().as_ref() == parent,
                    None => true,
                };
                continue;
            }
            Event::End(_) => {
                let Some(closed) = open.pop() else {
                    if is_inside {
                        // Nothing of interest follows, but the archive checks the part
                        // against its sum at the end.
                        io::copy(&mut reader.into_inner(), &mut io::sink())
                            .map_err(super::package::read_error)?;
                        return Ok(());
                    }
                    around -= 1;
                    continue;
                };
                match open.last_mut() {
                    Some(parent) => parent.children.push(Node::Element(closed)),
                    None => {
                        nodes = 0;
                        each(closed)?;
                    }
                }
                continue;
            }
            Event::Eof if around == 0 && !is_inside => return Ok(()),
            Event::Eof | Event::DocType(_) => return Err(ImportError::Damaged),
            Event::Text(text) => text.xml10_content().into_owned(),
            Event::CData(text) => text.xml10_content().into_owned(),
            Event::GeneralRef(reference) => match reference.resolve_char_ref() {
                Ok(Some(letter)) => letter.to_string(),
                Ok(None) => match reference.xml10_content().as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return Err(ImportError::Damaged),
                }
                .to_owned(),
                Err(_) => return Err(ImportError::Damaged),
            },
            Event::Empty(_) | Event::Comment(_) | Event::Decl(_) | Event::PI(_) => continue,
        };
        if let Some(parent) = open.last_mut() {
            match parent.children.last_mut() {
                Some(Node::Text(before)) => before.push_str(&text),
                _ => parent.children.push(Node::Text(text)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn children(xml: &str, parent: Option<&str>) -> Result<Vec<Element>, ImportError> {
        let mut found = Vec::new();
        for_each_child(xml.as_bytes(), parent, |element| {
            found.push(element);
            Ok(())
        })?;
        Ok(found)
    }

    #[test]
    fn the_children_of_an_element_are_read_as_trees() {
        let xml = "<?xml version=\"1.0\"?><w:d xmlns:w=\"x\"><w:b/><w:body><w:p w:id=\"1&amp;\">\
             <w:t> a&lt;&#233;<!-- no --><![CDATA[<b>]]></w:t></w:p><w:p/></w:body><w:z/></w:d>";
        let found = children(xml, Some("body")).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].attribute("id"), Some("1&"));
        assert_eq!(found[0].child("t").unwrap().text(), " a<é<b>");
        let names: Vec<_> = children(xml, None).unwrap();
        let names: Vec<_> = names.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["b", "body", "z"]);
        assert_eq!(children(xml, Some("none")).unwrap(), []);
    }

    #[test]
    fn a_hostile_or_broken_part_is_refused() {
        let bomb = "<!DOCTYPE d [<!ENTITY a \"aaaa\"><!ENTITY b \"&a;&a;\">]><d><p>&b;</p></d>";
        let deep = format!("<d>{}</d>", "<p>".repeat(DEEPEST + 1));
        for xml in [
            bomb,
            "<d><p>&b;</p></d>",
            "<d><p></d>",
            "<d><p>",
            "<d",
            "<d><p a=1/></d>",
        ] {
            assert!(
                matches!(children(xml, None), Err(ImportError::Damaged)),
                "{xml}"
            );
        }
        assert!(matches!(children(&deep, None), Err(ImportError::TooLarge)));
    }
}
