---
ref: manual-help
order: 13
title: "Risolvere i problemi"
seo_title: "Risolvere i problemi di Stesura: salvataggio e aggiornamenti"
description: "Che cosa fare se un altro programma ha cambiato il libro, se il testo non si salva o se un aggiornamento non arriva."
---
## Libro modificato altrove

Un altro programma, o una cartella sincronizzata, ha cambiato un file mentre avevi del testo non salvato. Stesura non scrive niente e ti chiede:

- **Conserva il mio testo** salva quello che è sullo schermo.
- **Carica il file e riapplica le mie modifiche** prende la versione sul disco e ci aggiunge le tue modifiche.

Se non sai quale scegliere, usa prima **Copia tutto il testo** e incollalo in un posto sicuro.

## Il testo non viene salvato

L'angolo della finestra dice **Non salvato** quando il disco è pieno, la cartella è di sola lettura o il disco è stato tolto. Rimuovi la causa e premi **Riprova**. Non chiudere la finestra prima, oppure copia il testo.

## Recupero necessario

Il computer si è fermato a metà di un salvataggio. Apri il libro: Stesura finisce il salvataggio o tiene tutte e due le versioni. In questo caso la seconda è nella cartella `conflicts` del libro.

## La libreria non è disponibile

La cartella è stata spostata, o è su un disco non collegato. Collega il disco e premi **Riprova**, o scegli il nuovo posto della cartella.

## Non trovo un comando

Forse appartiene a una funzionalità spenta. Guarda in Preferenze › [Funzionalità](../funzionalita-opzionali/).

## Un libro eliminato resta sullo scaffale

La versione Flatpak può usare il cestino del sistema solo per la cartella `Stesura` nei tuoi documenti. Se la libreria è altrove, elimina la cartella del libro con il gestore dei file.

## Non arrivano aggiornamenti

Gli aggiornamenti arrivano da Software, o con questo comando:

```sh
flatpak update
```

Se hai installato Stesura da un file `.flatpak` scaricato, non ha un indirizzo da cui aggiornarsi. [Installala dal link](../../installa/) una volta.

## Limiti noti della beta

- Trascinare del testo sulla pagina perde i segnaposto che contiene. Con taglia e incolla restano.
- La ricerca non guarda nelle note, nei Darlings e nelle note a piè di pagina.
- Il controllo ortografico conosce solo l'italiano e l'inglese.
- Le parole di un'intestazione, come "Capitolo uno", seguono la lingua dell'interfaccia, non quella del libro.
- I file esportati non sono ancora stati provati in Microsoft Word, in Apple Books o su un Kindle.

## Segnalare un problema

Scrivi nell'[elenco delle segnalazioni](https://github.com/paolo-santucci/stesura/issues), in italiano o in inglese: che cosa hai fatto, che cosa ti aspettavi, che cosa è successo. Non allegare il tuo manoscritto. Bastano poche righe inventate che mostrano il problema.
