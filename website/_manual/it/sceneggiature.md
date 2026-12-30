---
ref: manual-screenplays
order: 10
title: "Sceneggiature"
seo_title: "Scrivere una sceneggiatura su Linux: Fountain, PDF, Final Draft"
description: "Scrivi un copione in Stesura con elementi automatici, nomi suggeriti e pagine numerate. Importa ed esporta Fountain e FDX."
---
Attiva **Sceneggiatura** in Preferenze › Funzionalità. Il pulsante **+** della libreria offre allora **Nuova sceneggiatura**.

{% include shot.html name="screenplay" alt="Una pagina di sceneggiatura in inglese, con l'elemento della riga e l'elenco delle scene a sinistra." %}

## Scrivere

Scrivi come ti viene. Una riga che comincia con `INT.` o `EXT.` diventa un'intestazione di scena. Un nome in maiuscolo diventa un personaggio, e quello che segue è dialogo. Quando cominci un nome o un luogo già usato, il resto appare in grigio: premi <kbd>Tab</kbd> o <kbd>Invio</kbd> per accettarlo.

Se l'app non ha indovinato, scegli tu l'elemento della riga:

| Premi | Elemento |
|---|---|
| <kbd>Ctrl+1</kbd> | Intestazione di scena |
| <kbd>Ctrl+2</kbd> | Azione |
| <kbd>Ctrl+3</kbd> | Personaggio |
| <kbd>Ctrl+4</kbd> | Parentetica |
| <kbd>Ctrl+5</kbd> | Dialogo |
| <kbd>Ctrl+6</kbd> | Transizione |
| <kbd>Ctrl+7</kbd> | Inquadratura |
| <kbd>Ctrl+Invio</kbd> | Interruzione di pagina |
{: .keys}

In una sceneggiatura questi tasti scelgono gli elementi, quindi per cambiare vista usa i pulsanti in alto nella finestra.

## Scene e pagine

Il pannello a sinistra elenca le scene con la loro lunghezza in ottavi di pagina. Trascinane una per spostarla. Nell'angolo della finestra leggi la pagina e una stima della durata, un minuto per pagina.

Il frontespizio è la prima voce dell'elenco.

## I file

Una sceneggiatura è un file di testo nel formato [Fountain](https://fountain.io), che leggono anche altri programmi di scrittura. Puoi esportarla in PDF, Fountain o Final Draft (`.fdx`), e importare file Fountain e Final Draft con **Importa manoscritto…**.

Stesura non crea ancora dialoghi doppi, numeri di scena e segni di revisione.
