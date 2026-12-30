---
layout: page
lang: it
ref: install
permalink: /it/installa/
title: Installa Stesura
seo_title: "Installare Stesura su Linux con Flatpak"
description: "Installa la beta di Stesura su Ubuntu, Fedora, Debian, Arch o qualsiasi distribuzione Linux con Flatpak. Un link, aggiornamenti automatici, nessun account."
intro: Stesura è un Flatpak, quindi funziona su qualsiasi distribuzione Linux, su un computer Intel o AMD a 64 bit, e si aggiorna insieme alle altre app.
---
## Da Software

1. Scarica il [file di installazione]({{ site.beta_url }}).
2. Aprilo. Software di GNOME, o il gestore di applicazioni del tuo desktop, mostra Stesura con il pulsante **Installa**.

## Dal terminale

{% include command.html %}

Poi apri Stesura dalle tue applicazioni, o con `flatpak run io.github.paolo_santucci.Stesura`.

## Se il tuo sistema non ha Flatpak

Fedora e Linux Mint lo includono. Su Ubuntu installalo con `sudo apt install flatpak`. Per le altre distribuzioni segui la [guida di Flatpak](https://flatpak.org/setup/), in inglese. A Stesura serve anche l'ambiente di GNOME, che Flatpak scarica da [Flathub](https://flathub.org/) durante l'installazione.

## Aggiornamenti

Le nuove versioni arrivano in Software, o con `flatpak update`. La beta esce spesso, quindi aspettati qualche aggiornamento alla settimana.

Stesura è una beta. Funziona, e cambia spesso. Tieni una seconda copia di tutto quello che ci scrivi.
{: .note data-label="Prima di scriverci il tuo romanzo"}

## Rimuoverla

```sh
flatpak uninstall --user io.github.paolo_santucci.Stesura
```

I tuoi libri restano dove sono, nella cartella che hai scelto al primo avvio.

## E adesso

[Primi passi](../manuale/primi-passi/) ti accompagna nel primo avvio e nel tuo primo libro.
