---
ref: manual-backups
order: 7
title: "Istantanee, backup e file"
seo_title: "Istantanee e backup: le versioni precedenti del tuo libro"
description: "Torna a una versione precedente di un capitolo o del libro, trova i backup quotidiani e apri i file senza Stesura."
---
## Istantanee

Un'istantanea è il libro com'era in un certo momento. Stesura ne scatta una prima della prima modifica di ogni giorno. Scattane un'altra quando vuoi con <kbd>Ctrl+S</kbd>, per esempio prima di un grosso taglio.

Per guardarle scegli **Istantanee…** nel menu. Sono elencate nel margine: fai clic su una per aprirla. Le parole che nel libro non ci sono più sono segnate.

{% include shot.html name="snapshot" alt="Un'istantanea di un capitolo: la frase eliminata più tardi è evidenziata." %}

- **Ripristina questo capitolo** sostituisce il capitolo che stai leggendo.
- **Ripristina tutto il libro** sostituisce tutto.
- **Copia nei Darlings** tiene solo il brano che hai selezionato.

Prima di ripristinare, Stesura scatta un'istantanea dello stato attuale, così puoi ripensarci. Un'istantanea contiene il testo, i titoli e l'ordine dei capitoli. Non contiene le note, i Darlings e le tracce.

## Backup {#backup}

Una volta al giorno, mentre è aperta, Stesura raccoglie la libreria in un file ZIP con la data nel nome, e tiene gli ultimi 14. Sono nella cartella `backups` della libreria. Preferenze › Generale mostra l'ultimo e ti fa scegliere un'altra cartella, per esempio una che copi su un altro disco.

Le istantanee non sono nel backup.

Per tornare a un backup, estrai lo ZIP in una cartella nuova e vuota e scegli quella cartella in Preferenze › Generale › Cartella della libreria.

Un backup sullo stesso disco non serve se il disco si rompe. Tieni una copia anche su un altro disco o su un altro computer.
{: .note data-label="Una copia in più"}

## I file

La libreria è una cartella normale. Ogni libro sta dentro `books`, con un file Markdown per capitolo:

```text
Stesura/
  books/
    0197…/
      book.toml        titolo e ordine dei capitoli
      manuscript/      il testo, un file per ogni capitolo
      notes/           le note
      darlings/        i brani che hai tagliato
      history/         le istantanee
```

I file hanno per nome un codice, quindi un titolo nuovo non li sposta mai. La [descrizione del formato](https://github.com/paolo-santucci/stesura/blob/main/docs/FILE-FORMAT.md), in inglese, ha tutti i dettagli.

## Modifiche fatte da un altro programma

Se un file cambia mentre il libro è aperto, per via di un altro editor o di una cartella sincronizzata, Stesura se ne accorge e ti chiede prima di scrivere. Vedi [Risolvere i problemi](../risolvere-i-problemi/#libro-modificato-altrove).
