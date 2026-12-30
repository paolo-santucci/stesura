---
layout: page
lang: en
ref: install
permalink: /install/
title: Install Stesura
seo_title: "Install Stesura on Linux with Flatpak"
description: "Install the Stesura beta on Ubuntu, Fedora, Debian, Arch or any Linux distribution with Flatpak. One link, automatic updates, no account."
intro: Stesura is a Flatpak, so it runs on any Linux distribution on a 64-bit Intel or AMD computer, and it updates with your other apps.
---
## From the software center

1. Download the [installation file]({{ site.beta_url }}).
2. Open it. GNOME Software, or the software center of your desktop, shows Stesura with an **Install** button.

## From the terminal

{% include command.html %}

Then open Stesura from your applications, or with `flatpak run io.github.paolo_santucci.Stesura`.

## If your system has no Flatpak

Fedora and Linux Mint include it. On Ubuntu, install it with `sudo apt install flatpak`. For any other distribution, follow the [Flatpak setup guide](https://flatpak.org/setup/). Stesura also needs the GNOME runtime, which Flatpak downloads from [Flathub](https://flathub.org/) during the installation.

## Updates

New builds arrive in the software center, or with `flatpak update`. The beta is published often, so expect a few updates in a week.

Stesura is a beta. It works, and it changes often. Keep a second copy of anything you write in it.
{: .note data-label="Before you write your novel in it"}

## Remove it

```sh
flatpak uninstall --user io.github.paolo_santucci.Stesura
```

Your books stay where they are, in the folder you chose at the first start.

## Next

[Getting started](../manual/getting-started/) goes through the first start and your first book.
