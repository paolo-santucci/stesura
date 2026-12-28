# Stesura: specifica di prodotto e requisiti software

**Progetto:** Stesura · applicazione GNOME per autori  
**Versione:** 0.6 · specifica approvata dal committente nelle decisioni elencate; restano aperte le questioni di §20.1  
**Data:** 26 dicembre 2026  
**Baseline funzionale:** NEO Desktop 2.0.1, repository `paolo-santucci/neo`, commit `f559fd1f0cb9189ce62126b96967d0f5be3307dd` del 1 dicembre 2026.  
**Stato:** le decisioni marcate «decisione 15/12» sono approvate; tecnologie e valori non scelti esplicitamente restano proposte. Questa revisione riguarda la specifica, non lo stato dell’implementazione.

**Changelog 0.2:** nome Stesura confermato; rafforzati i requisiti di continuità del manoscritto, naturalezza dell’interazione, centralità delle HIG, strategia di implementazione indipendente e criteri di sviluppo/test. Tutti i requisiti funzionali della v0.1 sono mantenuti; licenza, App ID, dialetto Markdown e tecnologie candidate restano da validare.

**Changelog 0.3:** introdotti due vincoli trasversali: utilizzo integrale tramite tastiera (non soltanto i flussi principali) e CI/CD obbligatoria dal bootstrap, con quality gate, verifica del Flatpak e rilascio controllato. Conservati i requisiti precedenti.

**Changelog 0.4:** approvata l’architettura ibrida per rendering e paginazione: GTK/Pango per editing interattivo, motore Rust di paginazione, GTK/GSK per visualizzazione, Typst per composizione editoriale e PDF. ADR-03 e ADR-05 aggiornati; fattibilità da verificare mediante SP-01 e SP-05. Conservati tutti i requisiti precedenti.

**Changelog 0.5:** recepite le decisioni successive alla v0.4 (licenza GPL-3.0-only, App ID provvisorio, widget paginato dedicato con `GtkTextBuffer` condiviso, runtime GNOME 50 provvisorio, layout della finestra approvato, icone candidate). Decisioni del committente del 15 dicembre 2026: sceneggiature in Fountain con sidecar TOML; vista continua predefinita con Page views disattivata come NEO; pannello NOTES senza funzione commenti; libreria in cartella visibile scelta all’onboarding; TIT-06 approvato; card di continuazione rientrate; importazione NEO obbligatoria nella 1.0; elenchi, tabelle, link e immagini non supportati nel manoscritto ma preservati. Aggiunti glossario (appendice A), conflitti noti di scorciatoie (ADR-13) e questioni aperte (§20.1). Decisioni architetturali del 15 dicembre 2026: architettura modulare delle funzionalità (§13.1, MOD-01…09), con 15 funzionalità attivabili indipendenti a runtime ed escludibili in compilazione; regola Cards/Sceneggiatura; core portabile senza dipendenze GTK/GIO per non precludere una futura interfaccia mobile (§16.3, PORT-01…07, ADR-14). Stella polare del prodotto e regole di naturalezza verificabili (§1.0, NAT-01…10), con riferimenti UX e un insieme di compiti di riferimento con numero massimo di passi. Allineamento con la visione di prodotto approvata (`docs/canon/product-vision.md`): parità NEO sui risultati e non sui comportamenti, sceneggiatori alla pari dei romanzieri, Linux unica piattaforma per ora senza escluderne altre, tagline «Stay in the sentence.», intelligenza artificiale limitata alle copertine, link per le donazioni, ordine di priorità D1…D6, possibili evoluzioni future (§20.2). Conservati tutti i requisiti precedenti. Decisioni del 16 dicembre 2026: layout HIG standard al posto della barra inferiore di NEO (view switcher nell’header, pannelli BOOK e MARGIN, stato agli angoli, periferia attenuata; UX-14…16), F9/Shift+F9 per i pannelli e Ctrl+? per le scorciatoie (ADR-13). Navigazione da tastiera (UX-17): pannelli che seguono il caret, Ctrl+Pagina su/giù, Ctrl+J, Ctrl+L. Decisioni del 24 dicembre 2026: il pannello BOOK elenca solo pagine, parti e capitoli e le side cards passano in cima a MARGIN (UX-14, OUT-08); gli altri tipi di pagina si aggiungono dal menu del pulsante diviso «Nuovo capitolo» (UX-14, DOC-04).

**Changelog 0.6:** decisioni del committente del 26 dicembre 2026 su completamento, funzionalità e pubblicazione. Il formato dei file si congela a fine Milestone 13: da lì ogni modifica converte i libri da sola, dopo un backup (DAT-05). La pagina segue il tema del sistema finché l’autore non sceglie un profilo (UX-05). Un libro eliminato si può annullare e poi va nel cestino di sistema (LIB-04). Conteggio delle parole: un’elisione è una parola, conta solo il racconto (GOA-01). Il giorno di scrittura comincia alle 4 (GOA-01, STO-07). Backup nella libreria con cartella modificabile (STO-06). Uno sprint finisce a parole o a tempo (GOA-02). Poesia e pagine di note accese nelle librerie esistenti (OPT-01). Sei font inclusi (EDT-04). Copertine dipinte nella 1.0, nel pacchetto normale (PKG-05). Tutte le 17 lingue, con revisione obbligatoria solo per italiano e inglese (LNG-01). Un libro alla volta in una finestra; nessuna stampa diretta. Questioni Q-04 e Q-07 risolte; Q-01, Q-02, Q-05, Q-08 e Q-11 in parte. Correzione da verificare: formato KDP 5.5×8.5 (EXP-05).

## 1. Visione, obiettivi e perimetro

Applicazione di scrittura narrativa e sceneggiatura, nativa Linux, che conserva l'esperienza minimalista di NEO ma utilizza Rust, GTK 4, Libadwaita e documenti Markdown. Deve permettere di passare dall'idea al manoscritto esportabile senza interrompere il flusso creativo. Non è un editor Markdown generico, né un clone grafico di NEO.

**Mission:** A native GNOME word processor for authors, designed to make writing a book feel as natural as writing on paper.

Stesura è centrata sul libro, non sul documento o sulla gestione di un progetto. La struttura narrativa emerge dalla scrittura; l’interfaccia non deve costringere l’autore a interrompere il pensiero per amministrare capitoli, scene o file.

### 1.0 Stella polare: un flusso di scrittura naturale (decisione 15/12)

Stesura potrà allontanarsi da NEO e aggiungere funzionalità che NEO non ha. Ciò che non cambia è la stella polare: **il flusso di lavoro senza attriti**. Mentre l’autore scrive, l’applicazione si fa da parte; quando serve uno strumento, è a portata di mano, con un tasto o uno sguardo, senza navigazioni né clic superflui. Ogni nuova funzionalità, compresa quella oltre la parità NEO, deve rispettare le regole seguenti; in caso di conflitto con un’altra esigenza prevale questa sezione, salvo sicurezza dei dati e accessibilità.

**Ordine di priorità** (principi D1…D6 della visione di prodotto, `docs/canon/product-vision.md`, vincolanti anche per questa specifica). Quando requisiti o principi sono in conflitto si decide in quest’ordine:

1. **D1. Sicurezza dei dati:** le parole perse non si recuperano.
2. **D2. Accessibilità prima del flusso:** un autore che non raggiunge una funzione non ha flusso (KEY, NFR-04).
3. **D3. Flusso prima delle funzionalità:** se una funzionalità aggiunge passi a un compito di riferimento (BEN-01…18) o interrompe la scrittura, va riprogettata o scartata.
4. **D4. HIG prima di NEO:** in caso di disaccordo si seguono le HIG, salvo eccezione documentata da un ADR (come UX-14).
5. **D5. Core portabile prima della comodità:** GTK e GIO restano fuori dal core (§16.3).
6. **D6. Familiarità NEO come criterio di spareggio:** se nulla di superiore decide, si mantiene il comportamento di NEO.

**Riferimenti** (fonti in §21):

- Jef Raskin, *The Humane Interface* (2000): **luogo dell’attenzione** (l’autore ha un solo punto di attenzione; l’interfaccia non deve sottrarlo), **assenza di modi** (lo stesso gesto produce sempre lo stesso risultato), **abituazione** (le azioni ripetute diventano automatiche, perciò le conferme di routine vengono ignorate: meglio l’Undo).
- Mihaly Csikszentmihalyi, *Flow* (1990): lo stato di flusso richiede concentrazione continua, obiettivi chiari e riscontro immediato; ogni interruzione lo spezza.
- Mark Weiser e John Seely Brown, *Designing Calm Technology* (1995), e Amber Case, *Calm Technology* (2015): l’informazione sta alla periferia dell’attenzione e passa al centro solo quando serve.
- Jakob Nielsen, *Progressive Disclosure* (2006): mostrare prima l’essenziale, rendere disponibile il resto su richiesta.
- Card, Moran e Newell, *Keystroke-Level Model* (1980): il costo di un compito si misura contando operazioni elementari (tasti, puntamenti, preparazione mentale); serve a confrontare i percorsi e a fissare soglie.
- Legge di Fitts (1954) e legge di Hick (1952): il tempo per raggiungere un bersaglio cresce con la distanza e diminuisce con la dimensione; il tempo di scelta cresce con il numero di opzioni.
- GNOME HIG, principi di progettazione: *Design for People*, *Make it Simple*, *Reduce User Effort*, *Be Considerate*.

| ID | Regola | Verifica |
|---|---|---|
| NAT-01 | Nessun dialogo modale, popup o notifica che sottragga il focus durante la scrittura, salvo errori che mettono a rischio i dati (Raskin, Calm Technology). Stato, conteggi e salvataggio stanno alla periferia (angoli inferiori, UX-16) e non spostano il caret. | Inventario dei dialoghi: ognuno è avviato dall’autore o protegge dati; test che il focus resti nel testo durante autosave, sync e errori non critici. |
| NAT-02 | Assenza di modi: lo stesso gesto ha sempre lo stesso effetto nello stesso contesto. I modi inevitabili (Vim, focus, schermo intero, sprint) mostrano sempre il proprio stato e si lasciano con Esc o con lo stesso comando. | Ogni modo ha indicatore visibile e uscita da tastiera; nessun modo nascosto. |
| NAT-03 | Undo al posto delle conferme: le azioni reversibili non chiedono conferma; si annullano con un solo Undo. Le conferme restano solo per azioni non reversibili (Raskin, abituazione; UX-08). | Inventario delle conferme con motivazione; ogni azione senza conferma è annullabile. |
| NAT-04 | Il punto di scrittura è sacro: tornare dalla navigazione, da un pannello, da una vista o da un dialogo riporta caret, selezione e scorrimento dove erano (DOC-08, KEY-02). Esc torna alla scrittura da qualunque livello transitorio. | Test per ogni pannello, vista e dialogo: andata e ritorno senza perdita del caret. |
| NAT-05 | Le azioni frequenti durante la scrittura si eseguono senza cambiare vista e senza lasciare la tastiera (KLM: niente operatori di ritorno al mouse). Le azioni meno frequenti sono a un comando o a un menu di distanza. | Compiti di riferimento sotto, eseguiti solo da tastiera. |
| NAT-06 | Divulgazione progressiva: la superficie di scrittura mostra solo il testo; strumenti e pannelli compaiono nel contesto o su richiesta; le funzionalità sono spente in una nuova libreria (OPT-01, §13.1). Nessuna funzione resta introvabile: ogni azione è nel menu o nella guida scorciatoie (UX-13). | Test di prima utilizzazione; ogni azione ha un percorso scopribile. |
| NAT-07 | Menu e scelte brevi (Hick): menu contestuali con le azioni frequenti in alto e senza voci non pertinenti al contesto; bersagli del puntatore ampi e vicini al punto d’uso (Fitts). | Revisione HIG dei menu; nessun menu contestuale con voci disattivate non pertinenti. |
| NAT-08 | Riscontro immediato e mai bloccante (Flow): input→render entro NFR-01, salvataggi e operazioni lunghe fuori dal main loop, avanzamento visibile solo quando serve. | Benchmark NFR-01; nessun blocco della digitazione durante salvataggio, export o sync. |
| NAT-09 | Gate di regressione della naturalezza: una modifica non può aumentare i passi di un compito di riferimento; una nuova funzionalità aggiunge i propri compiti alla tabella con un massimo approvato. | Test automatici da tastiera che contano i passi; deroghe solo con ADR. |
| NAT-10 | Confronto con NEO (E2E-16): dove Stesura richiede più passi di NEO per lo stesso compito, la differenza va motivata da HIG, accessibilità o sicurezza dei dati (§18.2). | Tabella di confronto aggiornata prima di ogni release. |

**Compiti di riferimento.** Un *passo* è un’azione distinta dell’utente secondo il KLM: una combinazione di tasti, un clic o un puntamento con clic. Il testo digitato dall’autore (titolo, nota, parola cercata) conta come un solo passo, qualunque sia la sua lunghezza. Si parte con il caret nel testo, salvo indicazione diversa; il compito finisce quando l’autore può riprendere a scrivere nello stesso punto. I limiti valgono per il percorso solo da tastiera e sono massimi, non obiettivi.

| ID | Compito | Passi massimi | Note |
|---|---|---|---|
| BEN-01 | Creare un libro dalla libreria e iniziare a scrivere | 2 | UX-11 |
| BEN-02 | Nuova scena | 2 | Enter ×2, DOC-02 |
| BEN-03 | Nuovo capitolo | 3 | Enter ×3, DOC-02 |
| BEN-04 | Dare un titolo al capitolo corrente e tornare al testo | 3 | Comando, titolo digitato, conferma; TIT-02 |
| BEN-05 | Inserire un placeholder con nota e tornare al testo | 3 | Ctrl+Shift+X, nota, Esc; NOT-02 |
| BEN-06 | Inserire una nota a piè di pagina e tornare al testo | 3 | NOT-03 |
| BEN-07 | Mandare la selezione ai Darlings | 1 | A selezione fatta; NOT-04 |
| BEN-08 | Attivare o disattivare lo spellcheck | 1 | LNG-03 |
| BEN-09 | Correggere la parola sotto il caret con un suggerimento | 3 | Menu, scelta, conferma |
| BEN-10 | Cercare una parola nel libro e tornare al punto di partenza | 4 | Ctrl+F, parola, Enter, Esc; FIND-01 |
| BEN-11 | Saltare a un altro capitolo | 3 | Ctrl+L, titolo, Enter; capitolo adiacente con Ctrl+Pagina giù/su in 1 passo (UX-17) |
| BEN-12 | Aprire l’Outline e tornare a scrivere nello stesso punto | 2 | NAT-04 |
| BEN-13 | Leggere o modificare la nota della scena corrente | 2 | Pannello o card laterale, OUT-08 |
| BEN-14 | Spostare la scena corrente prima della precedente | 4 | Comando di spostamento, KEY-04 |
| BEN-15 | Creare uno snapshot manuale | 1 | STO-07 |
| BEN-16 | Avviare uno sprint con un obiettivo | 4 | Funzionalità Obiettivi attiva; GOA-02 |
| BEN-17 | Esportare il libro in PDF | 4 | Più la conferma del selettore di file di sistema; EXP-01 |
| BEN-18 | Tornare alla scrittura da qualunque pannello, menu o popover | 1 | Esc |

I limiti sono una proposta da validare in SP-01 e nello studio comparativo con NEO (E2E-16); una volta approvati diventano il gate NAT-09.

### 1.1 Decisioni vincolanti

- Nome del prodotto: **Stesura**. Licenza GPL-3.0-only, coerente con il repository. App ID provvisorio `io.github.paolo_santucci.Stesura`, da confermare prima della prima pubblicazione su Flathub. Tagline approvata: «Stay in the sentence.» (15/12). L’icona definitiva rimane da approvare.
- Linux è per ora l’unica piattaforma supportata, senza escludere altre piattaforme in futuro (§16.3); distribuzione Flatpak; nessun Electron, browser incorporato o runtime JavaScript per l'interfaccia.
- Logica applicativa Rust, interfaccia GTK 4/Libadwaita tramite gtk-rs; conformità alle GNOME Human Interface Guidelines (HIG).
- Architettura di rendering approvata: GTK/Pango e paginazione Rust per l’editor, GTK/GSK per lo schermo, Typst per anteprima editoriale e PDF. Nessuna WebView; fattibilità dei componenti da validare negli spike.
- Markdown come formato canonico del contenuto narrativo; Fountain come formato canonico delle sceneggiature (decisione 15/12); metadati aperti e separati in TOML. HTML consentito solo come formato di import/export e clipboard, non come sorgente del manoscritto.
- Parità funzionale con tutte le funzionalità desktop di NEO presenti nella baseline, anche quelle opzionali, non solo il nucleo minimale. Il completamento del primo rilascio stabile richiede la copertura di tutti i requisiti obbligatori, non il solo prototipo.
- Outline Cards: ogni capitolo inizia su una nuova riga, anche se la riga precedente ha spazio residuo.
- Titolo facoltativo per ogni capitolo, modificabile mediante un'azione esplicita e coerente in tutte le viste.
- Italiano come lingua di scrittura e di interfaccia di prima classe. Nessuna rinuncia ai dizionari NEO esistenti.
- Tutte le funzionalità dell’applicazione devono essere utilizzabili esclusivamente da tastiera, dall’onboarding all’esportazione, senza mouse o touchpad.
- CI/CD obbligatoria dal bootstrap: ogni modifica deve superare controlli automatici di qualità e ogni release deve essere tracciabile, verificata e distribuibile come Flatpak.

### 1.2 Principi

Scrittura senza distrazioni; interfaccia progressivamente rivelata ma accessibile; nessuna notifica intrusiva durante la digitazione; nessun account obbligatorio; dati dell'autore leggibili senza l'app; nessuna perdita silenziosa di parole; salvataggi affidabili; niente rete per il lavoro ordinario. La minimalità è una proprietà dell'interfaccia, non una riduzione del perimetro funzionale.

Principi di interazione:

- **Continuous manuscript:** l’intero libro è percepito come un unico spazio di scrittura; i confini dei file sono invisibili.
- **Structure through writing:** un paragrafo, una scena o un capitolo nascono attraverso i gesti naturali della scrittura, senza passaggi amministrativi obbligatori.
- **Zero configuration writing:** dopo il primo onboarding non è necessario configurare ogni libro prima di poter scrivere; le impostazioni hanno valori sensati e modificabili.
- **Invisible complexity:** strumenti completi ma presentati nel contesto d’uso; niente dashboard, toolbar o pannelli permanenti non necessari al compito.
- **Keyboard first, keyboard-complete:** ogni operazione è eseguibile senza mouse o touchpad; le azioni frequenti hanno scorciatoie efficienti, quelle meno frequenti sono raggiungibili tramite focus e menu. Il mouse rimane facoltativo e pienamente supportato.
- **Non-interruptive editing:** niente sottolineature ortografiche automatiche durante la prima stesura, né suggerimenti non richiesti; errori critici comunicati in modo comprensibile e proporzionato.
- **Immediate typography:** un nuovo manoscritto ha subito la tipografia di un libro (font, rientri, capilettera, giustificazione) anche nella vista continua predefinita; l’autore non deve costruire stili o impaginazione per iniziare. Le pagine sono una vista facoltativa (OPT-01).
- **Reversible by design:** modifiche strutturali annullabili e parole recuperabili; nessuna perdita silenziosa.
- **GNOME native:** le HIG sono lo standard per design, navigazione, accessibilità, scorciatoie e feedback; NEO è lo standard di confronto per la fluidità del lavoro, non per l’aspetto grafico.

### 1.3 Interpretazione della parità

La parità riguarda i risultati, non i comportamenti (visione, B3; decisione 15/12): ogni capacità osservabile di NEO Desktop deve essere disponibile nella 1.0, ma un comportamento NEO può essere sostituito da uno migliore. I comportamenti di NEO (per esempio la navigazione tra viste e finestre) sono la base di partenza da migliorare dove possibile; quando nulla di superiore decide (D1…D5), si mantiene il comportamento NEO (D6). Non si replicano le scelte implementative Electron/HTML, i layout pixel-per-pixel o i bug. Pocket per iOS/Android, integrazioni macOS/Windows, updater Electron e installer AppImage non rientrano nel prodotto Linux-only. Versioni per altre piattaforme (mobile, macOS o altre) con interfaccia propria non sono un requisito, ma l’architettura non deve precluderle (§16.3). Le capacità desktop di utilizzo di una libreria sincronizzata esternamente, invece, restano obbligatorie. I servizi facoltativi già presenti in NEO (generazione copertine, invio bozza per email) sono conservati e isolati dal flusso offline. Il README contiene idee di roadmap: solo le capacità già implementate e riscontrate nel sorgente sono obbligatorie; non si promettono global end matter avanzati ulteriori non riscontrati.

### 1.4 Convenzioni

`SHALL`/"deve" indica un requisito obbligatorio. Gli identificativi sono stabili. I criteri di verifica accanto a ciascun gruppo costituiscono la base per i test di accettazione. Le tecnologie e i valori non esplicitamente scelti dall'utente sono proposte da validare, non decisioni irrevocabili. Le fasi di sviluppo ordinano il lavoro, non cancellano requisiti.

## 2. Esperienza utente e design GNOME

| ID | Requisito | Verifica di accettazione |
|---|---|---|
| UX-01 | Finestra `AdwApplicationWindow`, header bar nativa, menu primario e menu contestuali, nessuna menu bar tradizionale. | Tema e controlli seguono GNOME; tutte le azioni restano raggiungibili. |
| UX-02 | Vista Libreria e vista progetto, con Manoscritto, Note, Outline e Darlings; navigazione coerente e ritorno alla libreria. | Cambio vista conserva documento, posizione, selezione ove applicabile. |
| UX-03 | Pannelli laterali di navigazione e strumenti contestuali apribili su richiesta e fissabili. Controlli discreti, non dipendenti esclusivamente dall'hover. | Mouse, tastiera e tecnologie assistive possono aprire/chiudere i pannelli; Esc ritorna all'editor quando appropriato. |
| UX-04 | Layout adattivo (`AdwOverlaySplitView`/`AdwNavigationSplitView`, breakpoint), supporto finestra stretta, HiDPI, input da tastiera e mouse. | Nessun comando essenziale tagliato a larghezze supportate; pannelli sovrapponibili. |
| UX-05 | Tema sistema/chiaro/scuro via `AdwStyleManager`; profili pagina Night, Paper e Light di NEO preservati come impostazioni della superficie di scrittura. Finché l’autore non ne sceglie uno, la pagina segue il tema del sistema: Night con lo scuro, Light con il chiaro (decisione 26/12). | Paper può mostrare pagina chiara in ambiente scuro; header e menu non hanno colori hardcoded; alto contrasto rispettato. |
| UX-06 | Brighter Interface separato per scrittura/libreria e viste ausiliarie, adattato a contrasto e leggibilità HIG. | La preferenza non rende testo, focus o controlli illeggibili; persiste al riavvio. |
| UX-07 | Modalità schermo intero, ritorno esplicito, modalità focus e scorrimento typewriter; controlli ridotti durante scrittura. | Entrata/uscita da tastiera; nessuna perdita della posizione. |
| UX-08 | Dialoghi nativi, toast discreti per esiti, errori comprensibili e conferme proporzionate al rischio. | Un errore di salvataggio non viene mascherato da un toast di successo; nessun pop-up promozionale. |
| UX-09 | Accessibilità: nomi/ruoli per controlli, ordine di focus, lettore di schermo, ridimensionamento del testo, indicatori non basati solo sul colore; alternativa a ogni drag-and-drop. | Verifica con Orca e navigazione senza mouse; high contrast e focus visibile. |
| UX-10 | Finestra preferenze, guida scorciatoie contestuale, dialogo About (`AdwAboutDialog`) con le note di rilascio al posto di un dialogo What's New separato, che sarebbe un pop-up (NAT-01, UX-08), e un link per le donazioni. | Funzioni attive elencate correttamente; note di rilascio raggiungibili dall’About senza apertura automatica; link donazioni presente anche nei metadati AppStream; aggiornamenti demandati a Flatpak/GNOME Software. |
| UX-11 | Avvio della scrittura senza passaggi obbligatori di configurazione del progetto, scelta del formato o apertura di singoli file dopo l’onboarding. | Dalla libreria, creare un libro e iniziare a digitare immediatamente; titolo e metadati possono essere completati senza interrompere la stesura. |
| UX-12 | Le azioni più frequenti (creare paragrafo/scena/capitolo, scrivere, navigare, inserire placeholder, correggere su richiesta) non richiedono cambi di vista o finestre di dialogo se non necessari al risultato. | Percorrere gli stessi flussi in NEO e Stesura; registrare gesti, passaggi obbligatori, spostamenti di focus e interruzioni. Motivare eventuali differenze richieste da HIG, accessibilità o sicurezza. |
| UX-14 | Layout approvato della vista progetto (decisione 16/12, sostituisce la barra inferiore di NEO): layout HIG standard. Header bar Libadwaita: interruttore del pannello BOOK all’inizio; al centro `AdwViewSwitcher` con Manoscritto, Note, Struttura (l’Outline, sezione 6) e Darlings (icona ed etichetta); alla fine ricerca, interruttore del pannello MARGIN e menu primario. Nelle finestre strette il selettore passa a `AdwViewSwitcherBar` in basso e l’header mostra titolo del libro e capitolo. Nessuna barra di stato (UX-16). Pannelli di utilità (`AdwOverlaySplitView`), chiudibili indipendentemente: a sinistra BOOK, la struttura (pagine editoriali, parti e capitoli con la loro nota; mai le sezioni dei capitoli, come nel pannello Chapters di NEO: decisione 24/12); a destra MARGIN, le marginalia del capitolo corrente (con Cards attiva, la card del capitolo e quelle delle sue sezioni con quella del cursore evidenziata, OUT-08; placeholder aperti, Darlings tagliati da quel capitolo; nessun collegamento alla pagina note, che si apre dal selettore: decisione 26/12) e, nell’Outline, LOOSE CARDS. La vista Note contiene le pagine note libere del libro e dei capitoli (NOT-01) ed è distinta dal pannello MARGIN. Le azioni di aggiunta stanno in fondo agli elenchi, non nell’header; in fondo a MARGIN non c’è «Nuovo segnaposto» (il segnaposto si inserisce al cursore, NOT-02) ma, con Cards attiva, «Nuova sezione» / “New Section”, che aggiunge una sezione vuota al capitolo corrente (decisione 26/12); in fondo a BOOK «Nuovo capitolo» è un pulsante diviso la cui freccia apre il menu degli altri tipi di pagina (DOC-04), raggruppati e senza comparsa al passaggio del puntatore. Nelle finestre strette i pannelli si sovrappongono al testo. | Layout verificato a 1024×600 e a larghezza stretta; F9 apre/chiude BOOK e Shift+F9 apre/chiude MARGIN (F9 è lo standard HIG per il pannello di utilità; Shift+F9 è una convenzione di Stesura); nessuna navigazione duplicata; nessun tema o colore personalizzato dell’header. |
| UX-15 | Periferia attenuata: mentre l’autore digita, header bar, pannelli e indicatori di stato si attenuano (opacità) e tornano pieni subito al movimento del puntatore, al focus da tastiera fuori dal testo, a F6 o a qualunque comando che apra un elemento dell’interfaccia. Solo opacità su widget standard, nessun widget personalizzato. | Testo e icone attenuati restano ≥ 3:1 di contrasto; disattivata con alto contrasto; rispetta la riduzione delle animazioni e Brighter Interface; nessun controllo diventa irraggiungibile. |
| UX-16 | Stato agli angoli inferiori della finestra (Calm Technology): a sinistra capitolo e posizione; a destra parole di oggi, totale e stato di salvataggio. Ogni indicatore sta sul margine della superficie quando il pannello di quel lato è chiuso e nel piede del pannello quando è aperto. Un clic sul conteggio apre obiettivi e sprint (GOA). Nelle finestre strette lo stato passa al sottotitolo dell’header. | Non copre il testo né sposta il caret; raggiungibile con F6 e annunciato da Orca come regione live non invasiva; si attenua con UX-15. |
| UX-17 | Navigazione da tastiera senza lasciare il testo (decisione 16/12): i pannelli BOOK e MARGIN rispecchiano sempre la posizione del caret e non hanno una selezione indipendente; le scorciatoie spostano il caret e i pannelli lo seguono, aperti o chiusi. Ctrl+Pagina su/giù: capitolo precedente/successivo. Ctrl+J / Shift+Ctrl+J: placeholder aperto successivo/precedente. Ctrl+L: popover Vai a, che cerca titoli di capitoli e scene e note; Enter salta, Esc torna al caret. Per il resto dei pannelli: F6, frecce, Enter, Esc. | BEN-11 entro il limite; nessuna scorciatoia in conflitto con `GtkTextView`, GNOME Shell o le regole HIG; il ritorno al punto di partenza conserva caret e scorrimento (NAT-04). |
| UX-13 | Progressive disclosure senza compromettere la scopribilità: pannelli e strumenti avanzati disponibili su richiesta; azioni essenziali accessibili anche senza hover; nessuna duplicazione di strumenti non motivata. | Test di prima utilizzazione e flussi da tastiera/mouse; verificare che l'autore possa trovare gli strumenti senza mantenere aperti pannelli permanenti. |

**Componenti candidati:** `AdwHeaderBar`, `AdwToolbarView`, `AdwViewStack`/view switcher dove adatti, `AdwPreferencesDialog`, `AdwAlertDialog`, `AdwToastOverlay`, `GtkFileDialog`, `GAction`, `GMenuModel`. La scelta finale dei widget segue spike e HIG, non costituisce un vincolo sulla disposizione esatta.

### 2.1 Utilizzo integrale da tastiera (requisito trasversale)

La tastiera non è un'opzione di accessibilità da attivare, ma una modalità completa di interazione predefinita. Il requisito si applica a tutte le funzioni obbligatorie e opzionali quando attive, anche alle operazioni tradizionalmente affidate a hover, trascinamento, click destro o gesture. Non è necessario assegnare una scorciatoia dedicata a ogni azione: tutte devono comunque essere scopribili e raggiungibili senza puntatore. L'eventuale modalità Vim resta opzionale e non è un prerequisito.

| ID | Requisito | Verifica di accettazione |
|---|---|---|
| KEY-01 | Parità completa mouse/tastiera: onboarding, libreria, editor, note, Outline, Darlings, sceneggiature, preferenze, import/export, snapshot, servizi facoltativi e tutti i dialoghi. | Eseguire ogni azione della matrice funzionale con il solo input da tastiera. Nessuna azione esclusivamente hover, click, drag o touch. |
| KEY-02 | Focus iniziale prevedibile, visibile e coerente; Tab/Shift+Tab tra controlli secondo convenzioni GTK, frecce nei gruppi/list/grid, navigazione tra regioni mediante un comando esplicito (F6/Shift+F6 candidati), ripristino del focus e del cursore dopo menu, dialoghi e cambio vista. | Nessun focus intrappolato o perso; apertura pannelli chiusi, ritorno al manoscritto e layout adattivo verificati; focus visibile anche con UI attenuata o alto contrasto. |
| KEY-03 | Tutti i menu, popover, controlli rivelati e azioni contestuali sono raggiungibili e attivabili da tastiera; supportare il tasto Menu/Shift+F10 ove appropriato. Esc chiude il livello transitorio corrente o ritorna alla scrittura senza perdere dati; i dialoghi modali mantengono il focus secondo convenzioni GTK. | Aprire menu capitolo, libro, card, parola e note; scegliere o annullare l'azione; verificare il focus di ritorno. |
| KEY-04 | Alternativa semantica a ogni drag-and-drop: selezionare singoli elementi o intervalli, spostare/riordinare libri, scaffali, capitoli, scene e card, trasferire tra gruppi/scaffali/loose cards, convertire capitoli e sezioni, inviare testo ai Darlings e ripristinarlo. Comandi di spostamento o selezione destinazione con feedback accessibile e Undo ove previsto. | Stesso risultato, ordine, metadati e possibilità di recupero delle azioni col puntatore; nessuna simulazione del movimento del mouse richiesta. |
| KEY-05 | Editing senza interrompere il flusso: preservare Enter ×1/2/3, formattazione, ricerca, suggerimenti ortografici, aggiunta/modifica note e titoli, navigazione intercapitolo e selezione testuale; mantenere i comportamenti speciali per Outline, poesia, LitRPG e screenplay nei rispettivi contesti. | Scrivere, strutturare, correggere ed esportare un libro senza toccare il mouse; IME, layout IT/EN, tasti morti, selezione e modalità Vim testati. |
| KEY-06 | Azioni GTK condivise tra menu, comandi contestuali e scorciatoie (`GAction` e acceleratori ove opportuni); rispettare le scorciatoie standard GNOME e i tasti riservati al desktop e alle tecnologie assistive. Guida contestuale raggiungibile da tastiera, con scorciatoie visibili e aggiornate. | Mappa azioni/scorciatoie verificata per contesto e feature attive; nessuna collisione non risolta, nessuna scorciatoia globale necessaria. |
| KEY-07 | Le operazioni delegate al sistema (file picker, accesso directory, stampa, client email e altri portali) devono poter essere avviate e completate da tastiera nell'ambiente supportato; se un servizio esterno non è disponibile o accessibile, fornire un'alternativa da tastiera per quanto controllato da Stesura, ad esempio export locale. | Test del Flatpak reale su GNOME Wayland, inclusi portali; limiti dei servizi esterni esplicitati, nessuna promessa di controllo su tutte le applicazioni di terzi. |
| KEY-08 | Test keyboard-only obbligatori per ogni nuova funzionalità e regressione di navigazione/focus; tracciabilità delle azioni e dei test. | Inventario delle azioni con percorso da tastiera e test associato; copertura del 100% delle azioni funzionali applicabili prima della release, non solo dei flussi frequenti. |

**Criterio UX:** il requisito non è soddisfatto da un percorso teoricamente raggiungibile ma inutilmente laborioso. Le operazioni ripetute durante la scrittura devono poter essere eseguite con pochi gesti, senza cambiare vista o perdere il punto di inserimento quando non necessario. Le scorciatoie specifiche saranno definite con le HIG e validate negli spike; Tab ed Esc devono rispettare anche le semantiche di editing e IME del contesto, senza intercettazioni globali indiscriminate.

## 3. Libreria, autori, copertine e onboarding

| ID | Requisito | Verifica |
|---|---|---|
| LIB-01 | Onboarding minimale: nome autore facoltativo, anonimo, pantser/plotter, font e stile capilettera con anteprima, scelta della cartella della libreria; impostazioni modificabili. | Nuovo libro apre manoscritto vuoto o Outline secondo preferenza. |
| LIB-02 | Bookshelf visuale con scaffali etichettati, copertine, nuovo libro e nuova sceneggiatura; progressi dell'obiettivo sul libro. | Creazione, apertura e riordinamento persistono. |
| LIB-03 | Creazione/rinomina/riordino scaffali e spostamento libri fra scaffali; drag-and-drop e comandi equivalenti da tastiera. | Nessuna duplicazione o perdita di libri. |
| LIB-04 | Titolo libro modificabile, duplicazione indipendente del progetto (nel modulo Pen Names and Bound Shelves, Milestone 14), rimozione recuperabile (subito fuori dallo scaffale con Annulla, poi cartella nel cestino di sistema; decisione 26/12), esportazione dal menu contestuale. | Duplicato con ID nuovi; cancellazione nel cestino di sistema; se il cestino non è disponibile il libro resta e un messaggio dice perché; nel Flatpak il cestino funziona nella cartella `Documenti/Stesura` (decisione 27/12), non nelle cartelle concesse dal portale; fallimento lascia originale intatto. |
| LIB-05 | Più autori/pseudonimi, cambio/rinomina autore, scaffali per autore, reshelve. | Eliminare un autore trasferisce i libri/scaffali a un altro, senza distruggerli. |
| LIB-06 | Libreria in una cartella visibile dell’utente, scelta all’onboarding tramite portale con proposta predefinita `~/Documents/Stesura` (cartella documenti XDG localizzata), mai nascosta nei dati della sandbox (decisione 15/12). Zoom della libreria, gestione e cambio cartella libreria, riapertura dello stato recente. | Cambio cartella non sposta implicitamente dati; avviso chiaro e scelta consapevole. |
| COV-01 | Copertine astratte generate localmente con seed riproducibile, almeno sei stili grafici e sei template tipografici equivalenti a NEO, titolo/autore in testo reale. | Nuovo libro ha una copertina offline; reseed esplicito, senza cambiare testo. |
| COV-02 | Import immagine copertina (drag/drop o file picker), rapporto indicativo 2:3, sostituzione/ripristino; conservare file originali. | La copertina compare in libreria ed export dove prevista. |
| COV-03 | Copertine dipinte dal testo, su richiesta, con chiave OpenAI dell'utente; abilitazione dopo 1.000 parole, rigenerazione e passaggio seeded/painted senza perdita. | Nessun invio senza opt-in; lavorazione asincrona nell'app; errori/costi gestiti; testo condiviso esplicitato, titolo/autore non inviati come campi di lettering. |
| COV-04 | Credenziali separate dalla libreria in secret store compatibile con sandbox; fallback sicuro senza persistenza in chiaro; rimozione chiave. | Backup, log e file progetto non contengono segreti. |

## 4. Manoscritto e struttura del libro

| ID | Requisito | Verifica |
|---|---|---|
| DOC-01 | Editor WYSIWYG nativo: un unico manoscritto continuo, anche se composto da molti file Markdown. Scorrimento, navigazione, selezione, taglio/copia/incolla, scrittura e cancellazione attraversano i confini dei capitoli senza apertura manuale di documenti. I cambi strutturali risultanti mantengono dati, note e titoli recuperabili. | Sintassi Markdown nascosta; selezione da tastiera e mouse a cavallo di capitoli; modifica/Undo intercapitolo, conservazione del caret e della struttura, salvataggio dei soli file interessati. |
| DOC-02 | Enter crea paragrafo, due Enter creano separatore di scena, tre Enter nuovo capitolo; comportamento speciale rispettato in poesia, box e script. | Sequenze consecutive e Undo corretti, IME non interpretato come comando. |
| DOC-03 | Numerazione automatica capitoli, inserimento, riordino, split/merge, eliminazione recuperabile; almeno un capitolo per libro. | Numeri rigenerati senza mutare ID, note o riferimenti. |
| DOC-04 | Capitoli numerati, non numerati, prologo, epilogo, Parti, copyright, dedica, epigrafe, indice, ringraziamenti, autore; ordine coerente e trasformazioni contestuali. | Prologo/epilogo esclusi dalla numerazione; un solo indice e nessuna conversione che nasconde testo esistente. |
| DOC-05 | Opzione di ripartenza numerazione da 1 a ogni Parte; storia con un solo capitolo senza intestazione artificiale di default. | Inserire secondo capitolo rinumera; impostazione Parte propagata a TOC/export. |
| DOC-06 | Capitolo esportabile autonomamente, navigazione per capitolo e conteggi, note sintetiche nella lista. | Il file esportato contiene solo il capitolo scelto e le sue note pubblicabili. |
| DOC-07 | Taglio/copia/incolla con formattazione e incolla solo testo; selezione totale, Undo/Redo testuale e strutturale, scorciatoie. | Round-trip clipboard tra progetti e Undo su cambi struttura senza perdita di scrittura successiva. |
| DOC-08 | Ripristino ultimo punto di scrittura e posizione; gestione separata dei movimenti che non sono edit. | Riapertura coerente dopo riavvio o cambio vista. |

### 4.1 Titoli dei capitoli (modifica richiesta M-02)

**Baseline verificata:** NEO già memorizza `book.chapterTitles`, modifica il titolo cliccando dopo il numero in `app/editor.js`, usa `chapterHeading` in `app/core.js` e prevede `Chapter titles only` per gli export. Il requisito non introduce un concetto inesistente, ma lo rende scopribile e coerente.

| ID | Requisito | Verifica |
|---|---|---|
| TIT-01 | Titolo facoltativo separato da numero, nota, testo e ID del capitolo. | Rinominare non rinomina necessariamente il file e non modifica il testo. Titoli duplicati ammessi. |
| TIT-02 | Azione visibile contestuale «Modifica titolo…» nel manoscritto, nella lista capitoli, in Outline List e Cards; anche editing diretto dell'intestazione ove ergonomico. | Si può assegnare/rimuovere un titolo da qualunque vista, con mouse o tastiera. |
| TIT-03 | Propagazione immediata del titolo a intestazione, navigazione, Cards/List, note, Darlings, ricerca e indice. | Una sola fonte di verità; nessuna copia divergente; persistenza dopo riapertura. |
| TIT-04 | Presentazione predefinita «Capitolo N – Titolo» (se assente, «Capitolo N»); opzione export solo titolo con fallback al numero quando manca. Capitoli non numerati mantengono il proprio titolo. | Export PDF/DOCX/EPUB/MD/HTML/TXT e TOC coerenti. |
| TIT-05 | Il titolo non entra nel conteggio parole del corpo; rinumerazione, spostamento, snapshot, undo, duplicazione e ripristino conservano il titolo. | Test di round-trip e di spostamento intercapitolo. |
| TIT-06 | Approvato (decisione 15/12): storia singola con titolo esplicito mostra il titolo se impostato; la storia singola senza titolo mantiene il comportamento NEO privo di capitoli. | Nessuna intestazione artificiale; il titolo non si perde in export. |

## 5. Tipografia, editing e visualizzazione

| ID | Requisito | Verifica |
|---|---|---|
| EDT-01 | Grassetto, corsivo, grassetto+corsivo, sottolineato, barrato; formattazione da scorciatoie e azioni contestuali, Markdown emphasis opzionale durante digitazione/incolla. | Formati sopravvivono a salvataggio, copia e export; Undo immediato conserva i delimitatori se l'autore lo desidera. |
| EDT-02 | Smart typography locale-aware: caporali/virgolette, apostrofi, due trattini in lineetta lunga, tre punti in ellissi, maiuscole intelligenti, abbreviazioni e regole per lingua; preservare convenzioni già adottate nel libro. | Test per italiano, francese, tedesco, inglese e altre lingue baseline; nessuna modifica inattesa a testo importato. |
| EDT-03 | Paragrafo di prosa con rientro, flush paragraph (Shift+Enter), poetry paragraph (Ctrl+Shift+Enter) anche sotto intestazione prima della prosa; poesia di default in corsivo ma modificabile. | Transizioni di stile e round-trip con righe, spazi e versi intatti. |
| EDT-04 | Capilettera Literary, Fantasy, Sci-Fi, Off; font corpo inclusi: Gelasio, TeX Gyre Pagella, Libre Baskerville, Source Serif, Jost e iA Writer Quattro (decisione 26/12); font di sistema opzionali, con la funzionalità Alignment and other fonts. | Capilettera sul primo paragrafo di prosa, non su box o verso; layout e export conformi. |
| EDT-05 | Allineamento sinistra/centro/destra/giustificato per paragrafo, e allineamento prosa dell'intero libro con un solo Undo. | Poesia, flush, separatori e pagine speciali non vengono alterati dall'azione globale. |
| EDT-06 | Larghezze Regular/Wide/Wider, dimensione font, zoom, reset, zoom per vista; visualizzazione continua, pagine singole e due pagine affiancate con numerazione. | Il cambio layout non altera Markdown; impaginazione non spezza impropriamente Unicode. |
| EDT-07 | Mostrare segni non separabili (spazi/trattini) su richiesta, conservando i caratteri Unicode originali. | Decorazioni assenti da file ed export. |
| EDT-08 | Typewriter scrolling; focus Off/Paragraph/Sentence; fullscreen. | Posizione riga stabile, passaggio focus senza perdita di contrasto/accessibilità. |
| EDT-09 | Modalità Vim opzionale: normal/insert/visual, navigazione h/j/k/l, parole, righe, frasi, paragrafi, capitoli, gg/G, mezza pagina, i/a/I/A/o/O, selezione yank/delete, x, / e n/N. | Azioni non interferiscono con input normale quando Vim è disabilitato. |
| EDT-10 | LitRPG: `[[` a inizio riga apre box monospazio, Enter aggiunge righe, Enter su ultima riga vuota chiude, Shift+Enter aggiunge riga vuota, Backspace all'inizio torna prosa; Undo conserva delimitatori. | Spazi, colonne, blank lines, copy/paste e export mantenuti; smart typography esclusa nei box. |

## 6. Outline: List, Cards e loose cards

Nomi nell’interfaccia (approvati dal committente il 25 e 26/12; la parola «scheda» non compare mai): la vista è **Struttura** / “Structure”, la List è la **Scaletta** / “Outline”, le Cards sono la **Bacheca** / “Corkboard”, la nota di un capitolo o di una sezione è la sua **Traccia** / “Sketch”. In questo documento Outline, List e Cards restano i nomi dei requisiti.

| ID | Requisito | Verifica |
|---|---|---|
| OUT-01 | Due rappresentazioni dello stesso outline, Cards e List; il manoscritto determina capitoli e sezioni fra separatori, senza una struttura parallela incoerente. | Modifiche in ogni vista immediatamente coerenti con le altre. |
| OUT-02 | Card capitolo e card sezione; note modificabili, testo iniziale del manoscritto come anteprima se nota assente; navigazione al testo; zoom delle card. | Pantser può ignorare Outline; le card nascono comunque dal manoscritto. |
| OUT-03 | Creazione capitoli/sezioni con +, Alt+Enter, Enter su card appena creata e Tab per avanzare; Esc/Enter vuoto termina la sequenza. | Creazione rapida da tastiera, senza duplicati. |
| OUT-04 | List: Enter nuovo capitolo, Tab nuova sezione/indentazione, Shift+Tab promozione sezione a capitolo; impedire conversioni non valide. | Nessuna perdita di testo; Undo e sincronizzazione Cards. |
| OUT-05 | Riordinare capitoli/sezioni e spostare sezioni fra capitoli trascinando card; comando alternativo; capitolo su altro capitolo diventa sezione; sezione promossa a capitolo. | Testo, note, riferimenti, conteggi e titoli preservati; undo strutturale. |
| OUT-06 | Multiselezione Ctrl-click, Shift-click, lasso; eliminazione/movimento come operazione unica, con Darlings per parole rimosse. | Ordine relativo preservato, una sola azione Undo, almeno un capitolo. |
| OUT-07 | Loose cards nel pannello contestuale: idee libere, sezioni, capitoli e scene di sceneggiatura possono uscire e rientrare dal manoscritto portando contenuto e metadati. | Fuori dal manoscritto non contribuiscono ai conteggi; cancellazione recuperabile; capitoli riposizionabili solo in posizioni valide. |
| OUT-08 | Ghost notes nel manoscritto e walking note vicino al testo mentre si scrive; Dismiss esplicito; side cards contestuali sincronizzate con posizione del cursore. | Le note ghost non entrano nel manoscritto né negli export; Dismiss non cancella la nota. |
| OUT-09 | Incolla outline da elenchi semplici e gerarchici (testo/clipboard HTML), interpretando livelli come capitoli/sezioni. | Anteprima o gestione chiara di casi ambigui; nessuna modifica non richiesta. |

### 6.1 Cards per righe di capitolo (modifica richiesta M-01)

In NEO le card scorrono come una sequenza continua, da sinistra a destra, poi a capo: più capitoli possono iniziare sulla medesima riga. Nella nuova applicazione ogni gruppo di capitolo occupa una fascia propria e inizia a sinistra su una riga nuova. Se un capitolo è troppo lungo, le sue sezioni proseguono su righe successive; il capitolo successivo non usa mai lo spazio libero a fine riga del precedente.

Esempio (larghezza utile: quattro card; le colonne dipendono da zoom e dimensione finestra):

```text
┌──────────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐
│ 1 La partenza│ │ Scena 1 │ │ Scena 2 │ │ Scena 3 │
└──────────────┘ └─────────┘ └─────────┘ └─────────┘
                 ┌─────────┐
                 │ Scena 4 │
                 └─────────┘
┌──────────────┐ ┌─────────┐
│ 2 Il viaggio │ │ Scena 1 │
└──────────────┘ └─────────┘
┌──────────────┐ ┌─────────┐ ┌─────────┐
│ 3 Il ritorno │ │ Scena 1 │ │ Scena 2 │
└──────────────┘ └─────────┘ └─────────┘
```

Le card di continuazione sono rientrate: le righe successive iniziano sotto la prima scena e la colonna della card capitolo resta vuota, così l’appartenenza al gruppo è leggibile senza colore (decisione 15/12, ROW-02).

| ID | Requisito | Verifica |
|---|---|---|
| ROW-01 | Il primo elemento di ciascun gruppo è la card del capitolo con numero/titolo e nota; inizia sempre su una nuova riga, allineata al margine iniziale. | Due capitoli senza scene non condividono mai riga, anche con finestra molto larga. |
| ROW-02 | Le scene/sezioni si dispongono a destra della card e vanno a capo soltanto nel gruppo corrente; appartenenza al gruppo leggibile anche senza colore. | Gruppo lungo su più righe; il successivo inizia dopo l'ultima riga occupata. |
| ROW-03 | Ridimensionamento/zoom ricalcola quante card entrano per riga senza violare ROW-01; nessuno scroll orizzontale obbligatorio in layout stretto. | Test con 1, 2, 4 e 8 colonne, titoli lunghi, 0/1/20 sezioni. |
| ROW-04 | Le Parti e pagine speciali rimangono distinguibili e iniziano su riga propria dove rappresentate; prologo, epilogo e capitoli non numerati seguono la stessa regola dei capitoli. | Nessuna commistione fra gruppi. |
| ROW-05 | Drag-and-drop fra gruppi, riordino, conversione capitolo/sezione, lasso, selezione e undo preservano il comportamento NEO. | Drop fra righe distingue inserimento capitolo da inserimento scena; focus e feedback espliciti. |
| ROW-06 | Le card di sceneggiatura restano per scena, con layout fluido: la regola del capitolo riguarda la narrativa, non introduce capitoli artificiali negli script. | Script invariato nel comportamento dell'Outline. |

## 7. Note, footnotes, placeholders, Darlings

| ID | Requisito | Verifica |
|---|---|---|
| NOT-01 | Note libere di libro e pagine note per capitolo, navigazione e anteprime, note sintetiche di Outline; copia dal manoscritto alle note. | Distinte dalle note pubblicabili; capitoli spostati conservano le proprie note. |
| NOT-02 | Placeholder/sticky note al cursore (Ctrl+Shift+X), testo modificabile e ancorato; indicatori capitolo, lista contestuale e globale, salto alla posizione, risoluzione. | Un placeholder può essere inserito senza abbandonare il flusso; segue testo spostato e non esce negli export. |
| NOT-03 | Footnotes numerate progressivamente in tutto il libro, inserimento Ctrl+Shift+N, popover di editing, ritorno alla frase, elenco a fine capitolo. | Numero calcolato, nota segue il riferimento, clipboard e export; rimozione recuperabile. |
| NOT-04 | Darlings: spostamento del testo selezionato tramite drag o scorciatoia/azione; archivio dei tagli con provenienza; ripristino al punto originario quando possibile. | Il testo sparisce dal manoscritto ma resta leggibile, formattato e recuperabile; se ancora non identificabile, scelta guidata del punto, mai perdita. |
| NOT-05 | Eliminare capitoli, sezioni, scene, footnote o loose cards con testo salva anche il contenuto e le note pertinenti nei Darlings; snapshot selezione verso Darlings. | Undo e restore su struttura modificata con riferimenti stabili. |
| NOT-06 | Darlings e cronologia snapshot accessibili nello stesso ambito di lavoro come NEO, con pannello contestuale. | Lettura del passato non muta il manoscritto. |

## 8. Lingue, spelling, lettura e ricerca

| ID | Requisito | Verifica |
|---|---|---|
| LNG-01 | Interfaccia i18n Gettext, selezione esplicita o lingua sistema, plurali e fallback; parità con lingue presenti nella baseline: en, fr, fr-CA, es, pt, pt-PT, de, de-CH, it, nl, pl, ro, ru, uk, hu, ko, vi. | Verifica cataloghi, assenza di chiavi mancanti in IT/EN; italiano e inglese revisionati; le altre lingue possono essere tradotte con l’aiuto della macchina, sono dichiarate tali e la loro revisione non blocca la 1.0 (decisione 26/12); fallback coerente. |
| LNG-02 | Lingua di scrittura indipendente dall'interfaccia, default segue interfaccia quando disponibile, scelta esplicita persiste; regole tipografiche coerenti con la lingua di scrittura. | Cambiare lingua UI non sovrascrive una lingua di scrittura scelta. |
| LNG-03 | Spellcheck on-demand, off a ogni avvio, nessuna sottolineatura finché non richiesto; suggerimenti contestuali, sostituzione, apprendimento parole personali, cache invalidata al cambio lingua. | Ctrl+; attiva/disattiva; risultati solo decorazioni, nessuna modifica automatica del testo. |
| LNG-04 | Dizionari offline per en-US, en-GB, en-CA, en-AU, fr, es, de, nl, pl, pt-BR, ro, hu, ru, uk, sv, da, el e **it**. | Ogni dizionario selezionabile compare nell'elenco e funziona nel Flatpak senza dipendenze host. |
| LNG-05 | Supporto accenti, apostrofi tipografici, Unicode composto/decomposto, normalizzazione rumena storica, trattini, flessioni e maiuscole contestuali. | Fixture linguistiche e suggerimenti; nessuna normalizzazione distruttiva del manoscritto. |
| LNG-06 | Controllo ortografico tramite Libspelling/Enchant/Hunspell o equivalente Rust validato; elenco lingue basato sui dizionari realmente disponibili, errori espliciti; licenze dei dizionari rispettate. | Test di pacchetto con rete disattivata e audit licenze. |
| LNG-07 | Read aloud dalla posizione del cursore, voce di sistema o servizio locale accessibile dalla sandbox, arresto con Esc/azione, Look Up parola selezionata, aperto su Wiktionary nel browser dell’autore tramite portale (decisione 28/12). | Nessun blocco dell'editor; lookup con fallback/errore esplicito se provider assente. |
| FIND-01 | Find & Replace nel libro, navigazione occorrenze, sostituzione singola/tutte e opzioni equivalenti a NEO; evidenziazioni temporanee. | Match fra capitoli, Unicode, sostituzione annullabile; non alterare markup strutturale. |

**Nota:** spellcheck italiano è aggiunta rispetto a NEO; NLP avanzato e Revision Lens non sono funzionalità NEO Desktop confermate e non vengono introdotte automaticamente. I dizionari e le traduzioni sono deliverable di parità, non esclusi perché il primo prototipo parte da IT/EN.

## 9. Obiettivi e statistiche

| ID | Requisito | Verifica |
|---|---|---|
| GOA-01 | Conteggio parole libro/capitolo, parole di oggi, obiettivo giornaliero e obiettivo libro, indicatore sulla copertina. Contano capitoli (numerati o no), prologo ed epilogo; non contano pagine editoriali, titoli e note. Un’elisione («l’amico») è una parola. Il giorno comincia alle 4:00 ora locale (decisioni 26/12). | Toggle del contatore; solo contenuto narrativo pertinente. |
| GOA-02 | Stanza progressi: grafico ultimi 30 giorni e andamento verso obiettivo, sprint che finisce a un numero di parole o dopo una durata, a scelta dell’autore all’avvio (decisione 26/12), con riepilogo. | Avvio/fine manuale e raggiungimento del target di parole e di tempo; feedback non intrusivo. |
| GOA-03 | Spostamenti di testo, split/merge, cambio tipo capitolo e rilettura esterna non costituiscono scrittura nuova. Merge conteggi giornalieri secondo comportamento NEO. | Test spostamenti non gonfiano progresso e sprint; import/sync non attribuiti come nuova digitazione. |
| GOA-04 | Script: contatore scene, pagine e durata stimata a un minuto per pagina, conteggio in ottavi di pagina per scena. | Valori coerenti con il layout della sceneggiatura. |

## 10. Sceneggiature

Romanzieri e sceneggiatori sono destinatari alla pari (visione, Audience; decisione 15/12): le sceneggiature hanno la stessa cura di esperienza, flusso e qualità della narrativa, pur essendo una funzionalità attivabile (§13.1). Nessun bisogno di mostrare controlli script quando è aperto un romanzo, né controlli di narrativa in una sceneggiatura.

| ID | Requisito | Verifica |
|---|---|---|
| SCR-01 | Nuovo Script dalla libreria, copertina tipo sceneggiatura, documento continuo con Courier Prime o equivalente conforme, pagine US Letter, numerazione e title page (titolo, autore, contatti, draft/data). | Creazione e impaginazione coerenti con PDF. |
| SCR-02 | Elementi Scene Heading, Action, Character, Parenthetical, Dialogue, Transition, Shot; Ctrl+1…7 e Tab/Shift+Tab; riconoscimento automatico INT./EXT., nomi maiuscoli, parentesi e TO:. | Test delle transizioni, modifica manuale, Undo di inferenze errate. |
| SCR-03 | Suggerimenti locali grigi per luoghi, DAY/NIGHT e prossimo interlocutore; accettazione Tab/Enter/freccia destra e rifiuto Esc/digitazione; (CONT'D) automatico disattivabile. | Suggerimento non accettato non viene salvato o esportato. |
| SCR-04 | Dopo Character Enter→Dialogue, dopo Dialogue Enter→Action, Enter successivo propone Character; Backspace corregge falsa inferenza; scene heading sottolineabile, page break manuale. | Sequenze identiche nei casi baseline; page break persistente, rimozione prevista. |
| SCR-05 | Pannello scene e Outline Cards per scena (Outline List se Cards è assente dalla build, MOD-08): heading modificabile, ottavi di pagina, cast, nota, anteprima prima riga; creazione, riordino, loose cards e ghost notes. | Spostamento conserva righe e scene ID; Undo; nessun titolo capitolo artificiale. |
| SCR-06 | Import/export Fountain e Final Draft FDX, anche paste Fountain e drag/drop file; PDF conforme al formato settore; titolo in grassetto, corsivo, sottolineato mantenuto negli export. | Test con fixture esterne; round-trip strutturale. |
| SCR-07 | Note, Darlings, placeholder, sprints, ricerca, snapshot e email bozza disponibili anche per script; formati export di narrativa non applicati impropriamente. | Funzioni comuni in entrambi i tipi di progetto. |

## 11. Antologie, libri composti e pagine editoriali

| ID | Requisito | Verifica |
|---|---|---|
| BND-01 | Legare uno scaffale in un solo libro (omnibus, trilogia, raccolta), conservando progetti originali; unbind reversibile. | Nessuna copia distruttiva; libri individuali ancora leggibili. |
| BND-02 | Pagine editoriali del volume: copyright, dedica, epigrafe, prologo/epilogo, ringraziamenti, autore; Parti opzionali prima dei titoli. | Editing nel contesto corretto; ordinamento preservato. |
| BND-03 | Export unico con copertina, indice, struttura Parti, numerazione continua o configurata; supporto EPUB, DOCX, PDF e formati applicabili. | Tutti i contributi inclusi una volta, nessuna perdita dopo unbind. |
| BND-04 | Metadati e opzioni editoriali per autore/volume: titolo, byline, biografia, altri libri e informazioni back matter dove previste. | Dati separati dal manoscritto e correttamente applicati al volume esportato. |

## 12. Import, export e stampa

| ID | Requisito | Verifica |
|---|---|---|
| IMP-01 | Import di manoscritti DOCX/TXT/MD, file picker e drag/drop; rilevamento titoli, capitoli, parti, separatori e formattazione riconoscibile. | Anteprima/report dei casi non riconosciuti, sorgente intatta. |
| IMP-02 | Import Chapters in libro esistente, inserimento capitoli mantenendo ID nuovi e ordine. | Undo e salvataggio non distruttivo. |
| IMP-03 | Import Fountain/FDX secondo SCR-06. | Fixture e diagnostica per elementi non supportati. |
| IMP-04 | Obbligatorio nella 1.0 (decisione 15/12): importazione migratoria di librerie NEO HTML/JSON, in sola lettura rispetto alla sorgente, con report di mapping e campi non convertibili. | Confronto inventario, parole, note, titoli, card, Darlings, snapshot, risorse; nessuna modifica all'originale. |
| EXP-01 | Export narrativa: EPUB 3 con TOC e metadati, DOCX editabile, PDF con pagine/bookmark, Markdown, HTML, TXT. | Fixture ricche, validatori indipendenti e apertura con lettori/editor esterni. |
| EXP-02 | Export libro intero, capitolo, antologia e sceneggiatura secondo tipi supportati; titoli, parti, note a piè di pagina, formati poesia/flush/LitRPG, copertina e allineamenti corretti. | Esclusione note di lavoro, placeholder, Darlings e decorazioni. |
| EXP-03 | Manuscript Format per agenti/editor (Shunn): DOCX/PDF, title page contatti e conteggio arrotondato, font Times New Roman o Courier, 12 pt, doppia spaziatura, margini 1 pollice, rientro mezzo pollice, header cognome/titolo/pagina, capitoli su nuova pagina a un terzo, # per scene, END opzionale. | Header e numerazione della storia da 1; titolo senza header; short-story layout; Parti ed epigrafe preservate; pagine editoriali escluse secondo baseline. |
| EXP-04 | Dialogo Manuscript Format ricorda contatti globali e override per libro, font e END. | Riavvio e round-trip di preferenze, Unicode intatto. |
| EXP-05 | Paperback for KDP: PDF interno e PDF template copertina affiancati; trim 5×8, 5.25×8, 5.5×8.5, 6×9 pollici, carta, ISBN, fiction notice, margini/gutter secondo regole KDP verificate al momento dell'implementazione. | Dimensioni PDF esatte; ricalcolo se cambio fascia pagine; numero pagine pari; capitoli a destra, pagine bianche senza header, numeri esterni. |
| EXP-06 | Paperback: sillabazione per lingua, evitare divisioni inappropriate, controllare font embedding, indice, front/back matter, dedica e link/testi autore/recensione; persistenza impostazioni. | Golden file e verifica manuale stampa; nessuna affermazione automatica di accettazione KDP. |
| EXP-07 | Email Draft to Myself (Ctrl+E): PDF con timestamp, SHA-256 del testo e allegato, configurazione destinatario; integrazione email di sistema via portal ove possibile, fallback esporta PDF e prepara messaggio. | Nessun invio automatico non autorizzato; test con client compatibile; hash riproducibile. Non è certificazione temporale legale. |
| EXP-08 | Esportazione e rendering fuori dal main loop, progressi/cancellazione, percorso destinazione ricordato; file temporanei sicuri e nessun overwrite silenzioso. | Editor reattivo; errori non danneggiano manoscritto o file preesistenti. |

**Decisione tecnica approvata:** Typst è il motore di composizione editoriale e di esportazione PDF; GTK/Pango con paginazione Rust è il motore di editing a schermo. L’anteprima editoriale e il PDF condividono la stessa composizione. Le pagine dell’editor possono differire da quelle dell’edizione pubblicata; per la sceneggiatura resta vincolante la coerenza richiesta da SCR-01. Verificare fedeltà, licenze, font e supporto Flatpak in SP-05. La scelta architetturale non equivale a una validazione sperimentale. I formati HTML/DOCX/EPUB possono usare markup internamente in quanto formati di scambio. Non si aggiunge una WebView alla GUI per emulare NEO.

## 13. Preferenze e progressive disclosure

| ID | Requisito | Verifica |
|---|---|---|
| OPT-01 | Preferenze permettono abilitare/disabilitare singolarmente e in blocco 15 funzionalità: i 12 gruppi NEO, con gli stessi raggruppamenti (Cards, Chapter notes pages, Poetry, Footnotes, Alignment and other fonts, Pen names and bound shelves, Painted covers, Page views, Focus mode, Read aloud/Look Up, Vim keys, More exports), più Sceneggiatura, LitRPG e Obiettivi/sprint (decisione 15/12, §13.1). | Lista con 15 voci, tutte off in una nuova libreria come NEO 2.0 (Poetry e Chapter notes pages restano accese nelle librerie che esistono già; decisione 26/12), inclusa Page views: un nuovo libro si apre nella vista continua (decisione 15/12); feature disponibili senza affollare la UI. |
| OPT-02 | Impostazioni Markdown emphasis, non-breaking marks, apertura nuovi libri, solo titoli export (impostazione di export del core, non legata a More exports, così nessuna funzionalità dipende da un’altra), lingua interfaccia/spellcheck, dimensione interfaccia (rispettando scaling GNOME). | Persistenza; disabilitare Markdown emphasis non modifica file esistenti. |
| OPT-03 | Feature off nasconde soltanto comandi superflui, mai contenuti già presenti: footnote, poesia, card, note, pseudonimi, antologie e copertine restano accessibili ed esportabili. | Round-trip con feature off non distruttivo. |
| OPT-04 | Preferenze visive per dispositivo (tema, font, zoom per vista, focus, page width, pagine, contatore, outline view, Vim, typewriter, brightness), contenuto e scelte di libro condivisibili. Formato della pagina, font del corpo e capolettera sono della libreria, perché decidono anche PDF ed export. | Due installazioni non si sovrascrivono impostazioni locali. |
| OPT-05 | Riferimento scorciatoie dinamico per contesto e feature attive; scorciatoie NEO Linux preservate salvo conflitti GNOME/accessibilità documentati. | Tutte le azioni raggiungibili da tastiera anche attraverso menu; niente scorciatoie globali invasive. |

### 13.1 Architettura modulare delle funzionalità (decisione 15/12)

Stesura conserva la modularità di NEO e la estende: ogni funzionalità attivabile è un modulo indipendente, che si può spegnere a runtime e omettere in compilazione (per esempio in un’eventuale versione mobile ridotta o in un’edizione semplificata). In NEO la modularità è solo un interruttore a runtime (`FEATURES` in `app/core.js`, `featureOn`), salvato in `library.json`, con il sottoinsieme Pocket indicato da `pocket: true`; il codice viene comunque distribuito per intero.

**Core sempre presente:** manoscritto continuo, capitoli e titoli, scene, Parti e pagine editoriali, note, placeholder, Darlings, snapshot e cronologia, ricerca, spellcheck, conteggio parole di base, Outline List, esportazioni di base, Undo/Redo, salvataggio e recupero.

**Funzionalità attivabili (15):** i 12 gruppi NEO con i loro raggruppamenti, più Sceneggiatura, LitRPG e Obiettivi/sprint.

| ID | Requisito | Verifica |
|---|---|---|
| MOD-01 | Registro delle funzionalità nel core: per ciascuna ID stabile, etichetta, descrizione, valore predefinito (off in una nuova libreria) e piattaforme supportate. Lo stato on/off è salvato nella libreria (`library.toml`), quindi seguito da tutti i dispositivi che la condividono, come in NEO. | Cambio di stato persistente e coerente su due installazioni della stessa libreria. |
| MOD-02 | Spegnere una funzionalità nasconde o disabilita le sue azioni (`GAction`), voci di menu, scorciatoie, pannelli e pagine di preferenze; la guida scorciatoie mostra solo le funzionalità attive. Le scelte dell’autore restano salvate e tornano alla riattivazione. | Test per ogni funzionalità: off nasconde tutti i suoi comandi; on li ripristina con le impostazioni precedenti. |
| MOD-03 | Ogni funzionalità è anche una Cargo feature: una build può ometterla. La build desktop le include tutte; profili ridotti ne scelgono un sottoinsieme. Omettere i servizi online facoltativi rimuove anche il permesso di rete dal manifest. | Compilazione e test del core da solo, del core con ciascuna funzionalità singolarmente, di tutte insieme e di ogni profilo dichiarato. |
| MOD-04 | Indipendenza completa: una funzionalità dipende solo dal core e dai suoi contratti, mai da un’altra funzionalità. Il livello di composizione dell’applicazione le collega tramite punti di estensione del core: azioni e menu, pannelli, gestione dei tasti, decorazioni dell’editor, contributi ai contatori, contributi all’export e pagine di preferenze. | Il grafo delle dipendenze non contiene archi tra funzionalità; la matrice di compilazione di MOD-03 lo verifica. |
| MOD-05 | Ogni tipo di contenuto (note a piè di pagina, poesia, LitRPG, sceneggiatura e altri) ha una metà di formato nel core (lettura, salvataggio, conservazione, visualizzazione, export) e una metà di interazione nel modulo (creazione, modifica, comandi, pannelli). Una funzionalità spenta o assente non fa mai perdere né nascondere contenuto esistente (OPT-03). | Aprire, modificare altro testo, salvare ed esportare un libro che usa ogni tipo di contenuto con la funzionalità relativa spenta e assente dalla build: round-trip senza perdite. |
| MOD-06 | Le funzionalità modificano il libro solo tramite i servizi del core per comandi, Undo/Redo, Darlings e salvataggio. Eliminare una loose card o una nota a piè di pagina finisce nei Darlings ed è annullabile con un solo Undo. | Test di Undo e Darlings per le operazioni di ogni modulo. |
| MOD-07 | Ordine dei tasti definito dal core, così i moduli non devono conoscersi: metodo di input (IME), poi modalità Vim, poi il blocco in cui si trova il cursore (box LitRPG, riga di sceneggiatura), poi stili di paragrafo (poesia, flush), infine Enter ×1/2/3 del core. | Test delle combinazioni Vim + LitRPG, Vim + sceneggiatura, poesia + LitRPG, con IME attivo. |
| MOD-08 | Regola Cards/Sceneggiatura: Cards e Sceneggiatura sono indipendenti in compilazione. Se entrambe sono nella build, una sceneggiatura usa sempre la bacheca delle card, comprese loose cards e card laterali, qualunque sia l’interruttore Cards, come in NEO; l’interruttore riguarda solo i romanzi. Se Cards non è nella build, la sceneggiatura usa l’Outline List (una riga per scena con numero, heading, ottavi, cast e nota). Il modello dell’Outline nel core descrive ogni elemento in modo neutro (numero, titolo, lunghezza, riga di dettaglio, nota), così Cards non conosce le scene e Sceneggiatura non conosce le card. Le note grigie sulle scene vuote appartengono alla Sceneggiatura. | Build con entrambe: script a card con interruttore Cards off. Build senza Cards: script in List, nessuna perdita di note. |
| MOD-09 | Nessun plugin di terze parti né caricamento dinamico di codice. | Nessun meccanismo di caricamento a runtime nel codice e nel manifest. |

**Dipendenze NEO rimosse dall’analisi:** l’opzione «Chapter titles only» diventa impostazione di export del core (OPT-02). Il motore di paginazione a schermo è un servizio del core usato da Page views e dalla Sceneggiatura (pagine US Letter sempre attive, SCR-01); Page views aggiunge solo le viste paginate dei romanzi. Il conteggio parole di base è nel core; Obiettivi/sprint aggiunge la stanza progressi e gli sprint, la Sceneggiatura contribuisce i propri contatori (pagine, ottavi, durata) senza conoscere Obiettivi.

**Conseguenza accettata:** poiché tutte le funzionalità sono off in una nuova libreria, anche Sceneggiatura, LitRPG e Obiettivi vanno attivati prima dell’uso (in NEO erano per tutti). Il costo di test resta lineare: ogni funzionalità da sola, tutte on, tutte off e ogni profilo di build, non tutte le combinazioni.

## 14. Persistenza Markdown e modello documentale

### 14.1 Schema proposto

```text
library/
  library.toml              # funzionalità facoltative accese
  shelves.toml              # scaffali, ordine dei libri e nome dell’autore dei nuovi libri
  custom-words.toml         # parole personali e lingua scelta per l’ortografia
  page.toml                 # formato della pagina, font del corpo, capolettera e titoli, a schermo, in anteprima e nel PDF
  books/<book-uuid>/
    book.toml               # titolo, autore, lingua, capitoli ordinati, opzioni export
    manuscript/<chapter-uuid>.md
    sections/<section-uuid>.md   # tag e nota-scheda della sezione (ADR-15)
    notes/<note-uuid>.md         # intestazione TOML tra due righe +++, poi il corpo
    darlings/<darling-uuid>.md
    loose/<uuid>.md              # sezioni o capitoli parcheggiati: formato fissato, funzione futura
    assets/                 # copertine e immagini, con metadati aperti
    history/<snapshot-id>/
  backups/
```

Sceneggiature (decisione 15/12): un file `.fountain` canonico per sceneggiatura, eccezione approvata alla persistenza Markdown perché Fountain è lo standard aperto in testo semplice leggibile da altri strumenti. Il serializzatore scrive sempre la sintassi forzata (`.`, `@`, `!`, `>` e simili) per ogni elemento la cui inferenza Fountain sarebbe ambigua, così una modifica esterna non cambia il tipo degli elementi. ID delle scene, note, placeholder e ancore stanno in un sidecar TOML (`script.toml`); i romanzi non usano più sidecar (ADR-15) e la sceneggiatura resta fuori da quella decisione. Fountain non ha un elemento Shot: la convenzione di rappresentazione è da definire in SP-02 e deve restare leggibile da altri strumenti. Un conflitto di sincronizzazione riguarda l’intero file della sceneggiatura.

```toml
schema_version = 2
[book]
id = "9ef45496-3a4b-4ce8-829a-d178a5899201"
title = "Il giardino delle ombre"
language = "it-IT"
format = "novel"
restart_numbering_by_part = false

[[chapters]]
id = "2bc0bc9d-e855-4eb6-84bf-bccbead9f9e3"
kind = "chapter"
title = "La partenza"
file = "manuscript/2bc0bc9d-e855-4eb6-84bf-bccbead9f9e3.md"
```

```markdown
La casa era rimasta esattamente come la ricordava.

«Sei tornato», disse una voce.

*Non ebbe bisogno di voltarsi.*

***

La porta era aperta.[^fn-1]

[^fn-1]: Nota dell'autore destinata alla pubblicazione.
```

Sezioni nel capitolo (grammatica del formato ADR-15, descritta in `docs/FILE-FORMAT.md`): la riga `***` da sola è un'interruzione di sezione tipizzata e occupa una posizione nel testo visibile. L'identità di una sezione è il marcatore `[]{#s-<uuid>}`, un blocco a sé, tipizzato solo come primo blocco del capitolo o subito dopo un `***`; altrove, come secondo marcatore della stessa sezione, con UUID maiuscolo o malformato, o nella vecchia forma `*** {#s-<uuid>}`, è un blocco sconosciuto conservato byte per byte. Il marcatore non occupa posizioni nel testo visibile. Un `***` senza marcatore si apre senza identificatore, che riceve solo alla prima modifica del capitolo. Un capitolo solo marcatore, un `***` finale e due `***` consecutivi sono sezioni vuote e fanno round trip byte per byte.

File degli elementi (note, Darlings, schede di sezione): ciascuno è un file `<uuid>.md` in `notes/`, `darlings/` o `sections/`, con un'intestazione TOML tra due righe `+++`, una riga vuota e un corpo nel dialetto dei capitoli (descritti in `docs/FILE-FORMAT.md`). L'intestazione ha `schema_version = 2`; la nota aggiunge `order` e `target` (libro, capitolo, sezione o punto), il Darling `order` e un'origine facoltativa (capitolo, sezione, parole vicine); il file di sezione non ripete il proprio identificatore. Le chiavi sconosciute sono conservate e contate nel rapporto di caricamento (solo il numero, mai il nome). Un file di elemento che non si può leggere (non regolare, non UTF-8, senza intestazione, intestazione non valida o altra versione) è riportato nel rapporto, non è mai riscritto né cancellato e non impedisce di aprire il libro; una cartella assente o vuota non è mai letta come cancellazione dei suoi elementi; una cartella che non è una vera directory è segnalata e non vi si scrive. Gli indici `index.toml` non sono più letti. Le note con lo stesso `order` sono elencate per UUID.

Il titolo del capitolo è canonico nel manifest, non duplicato obbligatoriamente nel corpo Markdown. In esportazione può essere emesso come heading. Nessun nome di file dipende dall'ordine o dal titolo.

La struttura su disco non deve determinare la struttura dell’interazione: l’adapter editor espone una vista logica continua dell’intero manoscritto, proiettando le operazioni sui file e sugli ID appropriati. Un singolo buffer oppure una composizione di buffer sono ipotesi tecniche, non requisiti; la scelta deve superare SP-01 e DOC-01.

### 14.2 Dialetto e modello

CommonMark come base; estensioni documentate per footnotes, strike, underline, poetry/flush, allineamento, LitRPG (fenced block), page break e screenplay elements. I caratteri tipografici sono Unicode reale. Le estensioni dovranno usare una grammatica limitata e leggibile (ad es. direttive/fenced blocks e metadati sidecar), non HTML nascosto. Un paragrafo visuale semplice resta un paragrafo Markdown semplice. Elenchi, tabelle, link, immagini e intestazioni nel testo dei capitoli non sono supportati, come in NEO (decisione 15/12): l’editor non li crea; testo incollato o trascinato li appiattisce come NEO (voci di elenco e celle diventano paragrafi, i link conservano solo il testo visibile, le immagini sono rimosse); se un file li contiene già, vengono preservati intatti e mostrati in sola lettura, mai scartati. L’incolla di elenchi nell’Outline resta regolato da OUT-09. Il parser e serializzatore devono preservare anche contenuto sconosciuto o rifiutare modifiche non lossless in modo esplicito, senza scartarlo. La sintassi dei capitoli è fissata dall'ADR-15 (approvato il 2026-12-22) ed è descritta in `docs/FILE-FORMAT.md`: un sottoinsieme del Markdown di Pandoc letto da `pandoc -f markdown` (riferimento: Pandoc 3.15). Ogni elemento ha una sola grafia: corsivo `*x*`, grassetto `**x**`, grassetto e corsivo `***x***`, sottolineato `[x]{.underline}`, barrato `~~x~~`, paragrafo senza rientro `[x]{.flush}`, strofa di righe che iniziano con `| `, interruzione `***`, marcatore di sezione `[]{#s-<uuid>}`, ancora `[]{#a-<uuid>}`, placeholder `[promemoria]{#p-<uuid> .placeholder}`. Ogni altra costruzione, anche valida in Pandoc, è un nodo sconosciuto conservato byte per byte; una modifica che produrrebbe una forma non canonica è rifiutata, mai riscritta. I caratteri che Pandoc leggerebbe come markup sono preceduti da barra rovesciata secondo una tabella unica (`RULES` in `crates/stesura-core/src/markdown/escape.rs`), verificata da un test che esegue Pandoc. Sintassi di sceneggiature e altri elementi (allineamento, LitRPG, page break) resta da congelare dopo SP-01/SP-02.

| ID | Requisito | Verifica |
|---|---|---|
| DAT-01 | AST tipizzato, indipendente da GTK; ID stabili per libro/capitolo/scena/nota e mapping fra offset UTF-8, caratteri GTK e grafemi. | Test accenti, emoji, CJK, combinazioni Unicode e selezioni. |
| DAT-02 | Round-trip semantico lossless Markdown↔AST↔buffer editor, con rappresentazione esplicita di ogni elemento supportato; documenti non modificati non riscritti. | Property test e golden files per tutte le combinazioni, 100 cicli di apertura/salvataggio. |
| DAT-03 | Separare decorazioni UI da contenuto; nessun ghost, highlight, numero calcolato o cache NLP nel testo. | Diff e test di export. |
| DAT-04 | Anchor robusti per scene, sticky, Darlings, footnote e posizione; usare ID e contesto testuale, rilevare anchor ambigui; migrazioni esplicite. | Spostamento e modifiche esterne non associano silenziosamente note a testo errato. |
| DAT-05 | Metadati con schema_version, convalida path relativi, migrazione con backup (obbligatoria da fine Milestone 13, quando il formato si congela; decisione 26/12), rifiuto traversal/symlink pericolosi; nessun database proprietario. | Libreria leggibile e ripristinabile da file; test corruzione e input malevolo. |
| DAT-06 | Formato canonico UTF-8, regole newline e serializzazione documentate; cache locali ricostruibili. | Eliminare cache non perde parole, note, struttura o preferenze editoriali. |

## 15. Autosave, sicurezza dei dati, backup e snapshot

| ID | Requisito | Verifica |
|---|---|---|
| STO-01 | Autosave incrementale solo file modificati; riferimento NEO debounce 800 ms, flush periodico ~20 s e su cambio vista/focus/chiusura; indicatori discreti. | Typing non bloccato; file invariati conservano hash/mtime; chiusura non perde buffer. |
| STO-02 | Scrittura durevole mediante file temporaneo, fsync e rename atomico dove supportati; fallback/errore esplicito su filesystem non compatibile. Transazioni/journal recuperabili per operazioni multi-file: un solo formato di intent (tag di operazione e scritture ordinate con testo prima/dopo, manifest per ultimo), validato in modo rigoroso. | Fault injection tra scritture, rename e crash; file precedente o nuovo completo, mai vuoto per errore. Un intent con tipo di file rimosso, identificatore non canonico, destinazione ripetuta o campo ignoto è `CorruptJournal`: conservato, mai riprodotto, libro bloccato. |
| STO-03 | Metadati con copia valida precedente, recupero da temporanei/backup, ricostruzione minima da file capitolo senza distruggere originali. | Apertura di manifest troncato con ripristino esplicito, contenuto non cancellato. |
| STO-04 | Monitoraggio filesystem GIO, aggiornamento su focus e polling di sicurezza; confronti di hash/generazioni, nessuna lettura sovrascrive save in corso. | File modificato esternamente e buffer pulito → adozione; entrambi modificati → conservare entrambe le versioni. |
| STO-05 | Replica comportamento conflitto NEO: capitolo locale resta sul posto e versione esterna diventa capitolo conflitto adiacente con provenienza/titolo; se versione esterna pulita rimuove testo, conservare quello spostato in Darlings. | Test due dispositivi, file mancanti/vuoti, modifica simultanea; niente last-write-wins. |
| STO-06 | Backup ZIP giornaliero, 14 copie, in background nell'app, esclusione history come baseline NEO; report file non disponibili, timeout per file e nessun blocco UI. Destinazione predefinita nella cartella della libreria, modificabile in Preferenze (decisione 26/12). | Backup ripristinabile; rotazione non cancella ultima copia valida; destinazione autorizzata. |
| STO-07 | Snapshot manuale Ctrl+S e automatico prima della prima modifica di ogni giorno (il giorno comincia alle 4:00, come in GOA-01); incrementale, manifest completo e hash per capitolo, immutabile dopo commit. | Snapshot riproduce ordine, titoli, tipi, testo e metadati necessari. Nessuno snapshot giornaliero a libreria immutata. |
| STO-08 | Snapshot manuali mantenuti fino a cancellazione, daily e pre-restore dopo 30 giorni; consolidamento prima di thinning/eliminazione. | Snapshot successivi rimangono completi anche se predecessore rimosso; eliminazione recuperabile. |
| STO-09 | Cronologia read-only, evidenziare parole rimosse, recuperare capitolo o tutto il libro con snapshot pre-restore e Undo; estrarre passaggi come Darlings. | Restore non distrugge modifiche correnti senza copia; test cronologia e confronto. |
| STO-10 | Undo/Redo strutturale almeno 50 azioni come NEO, mutazioni transazionali, preservare scrittura successiva alle azioni; Darlings se necessaria conservazione del testo divergente. | Sequenze split/merge/spostamento/cancellazione/restore/redo; nessuna perdita. |
| STO-11 | Libreria compatibile con sync esterno (Syncthing o cartella sincronizzata); nessun servizio sync proprietario richiesto. File remoti non disponibili non vengono interpretati come vuoti. | Test disco lento, file sparsi, I/O bloccato, permessi revocati; main loop resta reattivo. |
| STO-12 | Cestino tramite GIO se disponibile; se fallisce, conservare originale e spiegare. Protezione da import non fidati (limiti ZIP, XML sicuro, path, sanitizzazione HTML e immagini). | Test attacchi path traversal, archive bomb, risorse remote; nessuna esecuzione di contenuto. |

## 16. Architettura tecnica proposta

Monolite modulare Rust; confini fra dominio puro, adapters GTK, filesystem, lingua, esportazione. Nessun processo backend obbligatorio; task lunghi su worker con messaggi e cancellazione. GTK main thread esclusivamente per GUI.

```text
src/
  application/        # use cases, commands, session, undo
  domain/             # Library, Book, Chapter, Section, Screenplay, Annotation
  document/           # AST, operations, Markdown parser/serializer, anchors
  storage/            # repository, atomic writes, journal, snapshot, conflict
  editor/             # GTK buffer adapter, caret, selection, formatting
  layout/             # pagination, typography, position mapping, cache
  rendering/          # GTK/GSK screen rendering
  language/           # dictionaries, spellcheck, TTS, word counts
  outline/            # projection, cards layout, drag operations
  import/             # DOCX/TXT/MD/Fountain/FDX, NEO migration candidate
  export/             # format-neutral export model, format writers, Typst adapter, PDF
  covers/             # deterministic rendering, optional provider adapter
  ui/                 # GTK/Libadwaita, actions, dialogs, preferences
  platform/           # portals, GSettings, secrets, desktop services
```

| Area | Candidati | Condizione |
|---|---|---|
| GUI/editor | gtk4-rs, libadwaita-rs, GtkSourceView 5 o GtkTextView, GtkTextTag, Pango | Spike WYSIWYG, IME, Undo tag, accessibilità, drop cap e paginazione. |
| Markdown | pulldown-cmark + serializzatore controllato o equivalente | Dialetto lossless, offset mapping. |
| Metadati | Serde + TOML | Schema versionato, leggibilità. |
| Spelling | Libspelling/Enchant/Hunspell | Binding o adapter sicuro, distribuzione dizionari offline. |
| Paginazione interattiva | Rust + Pango; rendering GTK/GSK (approvato) | SP-01/SP-05: widget, mapping, reflow incrementale, accessibilità. |
| Stampa e anteprima editoriale | Typst (approvato) | SP-05: qualità, specifiche PDF, font, licenze e integrazione Flatpak. |
| Localizzazione | Gettext, GLib | Cataloghi e fallback. |
| I/O | Rust std, GIO | Scritture durevoli e accesso portal. |
| Build | Cargo + Meson (proposta) | Build offline riproducibile, risorse GResource e AppStream. |

### 16.1 Strategia di implementazione e principi di sviluppo

Stesura è un’implementazione indipendente, non un fork applicativo di NEO, Scribe o Skribisto. NEO costituisce la baseline funzionale e di interazione; le HIG costituiscono la baseline di design. Scribe (editor GTK/Markdown), Skribisto (dominio narrativo Rust), Apostrophe (UX GNOME) e altri progetti possono essere esaminati per singole soluzioni tecniche. Nessun riuso di codice o asset è già approvato: prima del riuso occorre verificare qualità, licenza, compatibilità, manutenzione e pertinenza rispetto ai requisiti. Non importare complessità di interfaccia o architetture altrui per mera convenienza.

Principi vincolanti di sviluppo:

- **TDD:** per ogni comportamento verificabile, partire da un test fallente, implementare il minimo necessario, rifattorizzare a test verdi; per ogni bug riproducibile, introdurre un test di regressione. Gli spike esplorativi non sono automaticamente codice di produzione.
- **Clean Code:** nomi espliciti, responsabilità leggibili, codice semplice, niente astrazioni speculative.
- **SOLID:** separare dominio, casi d’uso e dettagli GTK/I/O; dipendenze orientate verso il dominio; introdurre trait e astrazioni quando giustificati da un confine reale o dalla testabilità.
- **SLAP (Single Level of Abstraction Principle):** ogni funzione esprime operazioni a un livello di astrazione coerente.

La memoria tecnica del progetto è `DEVELOPMENT.md` nel [repository Stesura](https://github.com/paolo-santucci/stesura). Le decisioni approvate, i risultati degli spike e i compromessi tecnici devono essere mantenuti coerenti con quella documentazione. Questa specifica definisce il prodotto, non sostituisce la memoria tecnica né certifica lo stato del codice.

Non adottare SQLite come sorgente canonica. Non aggiungere Python, Node, JVM o dipendenze remote obbligatorie. Eventuali librerie esterne vanno motivate, auditate e incluse nel pacchetto quando necessarie.

### 16.3 Portabilità del core (decisione 15/12)

Linux è per ora l’unica piattaforma supportata. L’architettura non deve però precludere interfacce native per altre piattaforme in futuro (per esempio Android o macOS, con UI propria che chiama il core Rust). Al 15 dicembre 2026 dominio, Markdown, manoscritto continuo, sessione di editing, storage, journal e cronologia Undo non dipendono da GTK e la CI li compila senza GTK; gli algoritmi di paginazione dello spike non dipendono da Pango, solo la misura delle righe.

| ID | Requisito | Verifica |
|---|---|---|
| PORT-01 | Workspace Cargo con un crate core (dominio, documento, storage, sessione di editing, outline, layout, export) privo di dipendenze GTK, GIO, GLib e Flatpak; l’applicazione GTK e i moduli di interfaccia sono crate separati. | La CI compila e testa il core da solo e lo compila per un target Android (`aarch64-linux-android`). |
| PORT-02 | Accesso ai file dietro un’interfaccia del core: l’implementazione desktop usa percorsi, rename atomico, fsync e lock; un’altra piattaforma può fornire la propria (per esempio Storage Access Framework). Monitoraggio file, cestino e impostazioni stanno dietro interfacce analoghe, non nello storage. | Test del core con un’implementazione in memoria dell’interfaccia. |
| PORT-03 | Tempistica dell’autosave e raggruppamento delle azioni per l’Undo nel livello applicativo condiviso, non nel codice GTK. | Test senza GTK di autosave e raggruppamento. |
| PORT-04 | La paginazione chiede la misura delle righe tramite un’interfaccia; Pango è l’implementazione desktop. | Test del motore con una misura sintetica. |
| PORT-05 | Le posizioni del core sono in scalari Unicode; ogni interfaccia converte verso le proprie unità (GTK caratteri, Android UTF-16) al proprio confine (DAT-01). | Test di conversione con emoji, combinazioni e CJK. |
| PORT-06 | Traduzioni in cataloghi leggibili da ogni interfaccia (Gettext o equivalente), non stringhe cablate nel codice GTK. Per lo spellcheck preferire un correttore Rust compatibile con i dizionari Hunspell a Libspelling, legato a GTK (LNG-06 ammette un equivalente Rust). | Nessuna stringa utente cablata; spellcheck testato senza GTK. |
| PORT-07 | Servizi di piattaforma (portali, secret store, sintesi vocale, email) solo nel modulo `platform/` dietro interfacce del core. | Nessuna dipendenza di piattaforma fuori da `platform/` e dai crate di interfaccia. |


### 16.2 Architettura di rendering e paginazione (approvata)

**Stato:** approvata il 7 dicembre 2026. ADR-03 e ADR-05 sono parzialmente risolti: le responsabilità e le tecnologie principali sono decise, non la fattibilità del widget o i dettagli d’integrazione.

```text
Markdown <-> modello semantico Rust (AST, operazioni, ancore)
                |                             |
                v                             v
     Editing GTK + Pango               Adapter Typst
                |                             |
     Layout paginato Rust              Composizione editoriale
                |                             |
     Rendering GTK/GSK                 Anteprima e PDF
```

Il modello semantico è condiviso; non esistono due sorgenti autorevoli del contenuto. Le pagine sono rappresentazioni derivate, non file o entità narrative. L’eventuale sorgente Typst è un artefatto intermedio e non sostituisce Markdown. Il motore interattivo non dipende dal compilatore Typst per ogni tasto premuto. L’integrazione precisa di Typst (libreria o processo controllato), la sua versione, i font e il visualizzatore dell’anteprima saranno decisi dopo SP-05.

| ID | Requisito | Verifica di accettazione |
|---|---|---|
| PAG-01 | GTK/Pango per editing, layout Rust e GTK/GSK per le viste continua, pagine singole e affiancate, tutte modificabili; stesso modello, selezione, posizione logica del cursore e cronologia Undo/Redo. | Cambiare vista/zoom senza modificare il contenuto o perdere selezione e cronologia. |
| PAG-02 | Inserimento, cancellazione, selezione, navigazione e copia/incolla attraverso i confini di pagina e capitolo, con ricomposizione automatica; IME, Unicode, keyboard-only e Orca. | Digitare a fine pagina, cancellare a inizio pagina, selezionare e annullare attraverso più pagine; test UI e manuali. |
| PAG-03 | Ricalcolo incrementale dal primo punto invalidato finché le interruzioni e lo stato di layout successivi si stabilizzano; priorità alla zona visibile, cache invalidata per modifiche di font, dimensione e larghezza. | Confrontare layout incrementale e ricalcolo completo, misurare latenza e memoria su un romanzo di 150.000 parole; registrare hardware, risultati e soglie concordate. |
| PAG-04 | Typst per composizione editoriale e PDF (narrativa, manuscript format, screenplay e KDP); anteprima e PDF condividono gli stessi parametri e la stessa composizione. | Confrontare numero di pagine, geometria, font, note, segnalibri e testo selezionabile con fixture e PDF indipendentemente validati; SCR-01 resta obbligatorio. |
| PAG-05 | Separare layout, mapping testo/coordinate e rendering dai comandi di editing; calcoli testabili senza finestra GTK ove possibile. Operazioni editoriali lunghe cancellabili, senza bloccare il main loop; funzionamento offline nel Flatpak. | Test di regressione in CI, confronto mapping e layout, verifica sandbox e audit di dipendenze/font. |

**Rischio residuo:** GtkTextView/GtkSourceView non offrono una paginazione editoriale completa. Lo spike `spike/native-pagination` ha mostrato che `GtkTextTag` non può spezzare un paragrafo tra due pagine; la strada adottata è un widget GTK paginato dedicato che condivide lo stesso `GtkTextBuffer` della vista continua `GtkTextView` (6/6 test manuali e benchmark CI, vedi `DEVELOPMENT.md`). Ciò non equivale all’accettazione completa di SP-01/SP-05. In tale caso accessibilità, IME, caret, selezione e Undo/Redo non possono essere sacrificati. La corrispondenza pixel-per-pixel delle pagine narrative di editing con il PDF non è richiesta; la coerenza tipografica dell’anteprima editoriale con il PDF e i requisiti specifici della sceneggiatura rimangono obbligatori. Non introdurre HTML o WebView per risolvere la paginazione.

## 17. Flatpak, integrazione Linux e sicurezza

| ID | Requisito | Verifica |
|---|---|---|
| PKG-01 | Manifest Flatpak, GNOME Platform/SDK e Rust SDK extension compatibili con le versioni GTK/Libadwaita scelte; Cargo.lock e dipendenze vendorizzate. | Build offline da sorgente pulito con flatpak-builder, installazione e aggiornamento. |
| PKG-02 | App ID reverse-DNS stabile, provvisoriamente `io.github.paolo_santucci.Stesura`, coerente in desktop entry, AppStream metainfo, GApplication, GSettings, icona SVG e D-Bus. | GNOME Shell e launcher mostrano icona/nome corretti e associano la finestra all'app. |
| PKG-03 | Wayland nativo, fallback X11; tema di sistema; nessuna menu bar Electron. | Test GNOME Wayland, X11 se supportato, tema chiaro/scuro e scaling. |
| PKG-04 | Accesso alla libreria e ai file tramite portali e GIO; niente `--filesystem=host` o home indiscriminata come default. Unico accesso fisso: `xdg-documents/Stesura:create`, la cartella proposta al primo avvio, perché il cestino di sistema la accetti (decisione del committente, 27/12). Dati app in XDG sandbox. | Grant persistente per directory, riapertura, revoca, rename atomico, monitoraggio e trash testati nel pacchetto reale. |
| PKG-05 | Funzionalità core senza rete. Le funzioni opzionali di copertina online/lookup/email devono avere consenso e UX trasparente; le copertine dipinte (COV-03) fanno parte della 1.0 e del pacchetto normale: il permesso di rete entra nel manifest con quella funzionalità e non prima (decisione 26/12). Look Up ed email passano dai portali. | Modalità offline non degrada editing; nessun traffico senza azione pertinente; nessuna falsa promessa di permesso rete dinamico Flatpak. |
| PKG-06 | Integrazione con client email, speech e secret store senza accesso D-Bus indiscriminato; fallback espliciti se servizio assente. | Test dentro sandbox con servizi disponibili/non disponibili. |
| PKG-07 | Release con icona originale, screenshot, descrizione, licenze, AppStream validato, manifest e istruzioni riproducibili; Flathub proposto come canale, x86_64/aarch64 da validare. | Avvio da menu applicazioni e GNOME Software; lint manifest/metainfo. |
| SEC-01 | Nessuna telemetria, account o sincronizzazione remota obbligatoria. Segreti esclusi da file/export/diagnostica. | Audit dei flussi di rete e log; esportazione dati completa. |
| SEC-02 | Licenza GPL-3.0-only, coerente con il repository; audit SPDX di Rust crates, librerie, font, dizionari e asset. | NOTICE/licenze e sorgenti richiesti disponibili; se si riusa codice MIT di NEO, avvisi originali conservati. |

## 18. Requisiti non funzionali e test

| ID | Requisito | Criterio proposto |
|---|---|---|
| NFR-01 | Reattività. | Benchmark su hardware Linux di riferimento (da fissare): nessun I/O bloccante in UI, p95 input→render <50 ms su capitolo 10k parole come obiettivo, ricerca e export cancellabili. |
| NFR-02 | Scalabilità. | Progetto 100 capitoli, 200k parole, 500 card, migliaia di note; test di apertura, scorrimento, editing, zoom e riordino; budget da consolidare con misure. |
| NFR-03 | Affidabilità. | Zero perdita nei test di crash, conflitto e round-trip; no save distruttivo di campi sconosciuti. |
| NFR-04 | Accessibilità e localizzazione. | Tastiera-only, Orca, high contrast, 200% scaling, italiano/inglese senza stringhe mancanti, input IME e RTL ove applicabile. |
| NFR-05 | Manutenibilità. | TDD, Clean Code, SOLID, SLAP; test dominio indipendenti da GTK; cargo fmt/clippy/test, integration test in sandbox, UI test automatizzati dove fattibile, fixture di export e report regressioni. |
| NFR-06 | Riproducibilità e sicurezza. | Dipendenze pin, inventario licenze, controlli vulnerabilità, test parser/import, pacchetto Flatpak avviabile senza tool di sviluppo. |

### 18.1 Matrice di accettazione end-to-end

| Test | Scenario | Requisiti |
|---|---|---|
| E2E-01 | Onboarding → libro → 3 capitoli, titoli, prologo/epilogo, rinumerazione → riavvio. | LIB, DOC, TIT |
| E2E-02 | 3 capitoli con 0, 1, 20 sezioni, layout 1/2/4/8 colonne, zoom e resize, titolo lungo, Parti. | ROW-01…06 |
| E2E-03 | Card e List → scene spostate e convertite → loose card → ripristino → multiselezione → Undo/Redo. | OUT, STO-10 |
| E2E-04 | Markdown con corsivo, underline, strike, poesia, flush, footnotes, LitRPG e page break → edit, save, reopen, clipboard. | EDT, DAT, NOT |
| E2E-05 | Placeholder e Darlings con note e anchor → spostamento testo → riavvio → restore. | NOT, DAT-04 |
| E2E-06 | Dizionari IT/EN e tutte le lingue baseline in sandbox; accenti, elisioni, parole personalizzate; switch con pass attivo. | LNG |
| E2E-07 | Script con elementi, suggerimenti, scene, (CONT'D), pagine, notes; Fountain/FDX/PDF. | SCR, GOA |
| E2E-08 | Pseudonimi, duplicazione, reshelve, copertina, bind/unbind, export raccolta. | LIB, COV, BND |
| E2E-09 | Export tutti i formati, validazione EPUB, DOCX, PDF e KDP, titoli-only, note escluse. | EXP, TIT-04 |
| E2E-10 | Fault injection durante save, snapshot/delete/thinning, restore libro, backup/rotazione. | STO |
| E2E-11 | Due istanze/dispositivi con modifica esterna, conflitto, file non disponibile e revoca permessi. | STO-04/05/11, PKG-04 |
| E2E-12 | Tema GNOME, icona, installazione/update Flatpak, accessibilità e keyboard-only, feature off con contenuto esistente. | UX, OPT, PKG |
| E2E-13 | Obiettivi, sprint, conteggi dopo split/merge e sync, grafico 30 giorni. | GOA |
| E2E-14 | Cover online con opt-in e provider simulato, email bozza con hash e client compatibile, TTS/lookup disponibili e assenti. | COV-03/04, LNG-07, EXP-07, SEC |
| E2E-15 | Scrivere un manoscritto continuo con più capitoli, selezionare un passaggio intercapitolo, tagliarlo/incollarlo, annullare, riaprire; verificare metadati e note recuperabili, nessuna perdita. | DOC-01, DOC-07, DAT, STO |
| E2E-16 | Confrontare in NEO e Stesura: nuovo libro, scrittura, creazione scena/capitolo via Enter, placeholder, recupero di un Darling, spellcheck su richiesta e ritorno alla scrittura. Valutare passaggi, focus, dialoghi e interruzioni; motivare le differenze. | UX-11…13, DOC-02, NOT, LNG |
| E2E-17 | Solo tastiera: onboarding, libreria, libro, capitoli/titoli, note/placeholder/footnotes, spellcheck, ricerca, Darlings, snapshot, preferenze ed export tramite portal; verificare anche dialoghi di errore e ripresa del focus. | KEY-01…08 |
| E2E-18 | Solo tastiera: riordino scaffali/libri/capitoli/scene, selezione multipla, trasferimento loose cards, conversioni, bind/unbind, screenplay, copertine e servizi opzionali; ripristino/Undo, resize e focus visibile. | KEY-01…08, OUT, ROW, LIB, BND, SCR |
| E2E-19 | Validazione della pipeline: una modifica con test fallente o lint bloccante non può essere integrata; un tag valido produce artefatti tracciabili dopo i controlli, un tag con gate fallito non pubblica. | CI-01…10 |
| E2E-20 | Editing multipagina e intercapitolo, cambio vista/zoom, reflow incrementale, Unicode/IME e keyboard-only; confronto anteprima/PDF, script e KDP in Flatpak offline. | PAG-01…05, EDT-06, SCR-01, EXP |

### 18.2 Validazione della naturalezza

La sola disponibilità di una funzione non basta a dimostrare la parità d’esperienza. Prima del rilascio, eseguire i flussi principali in entrambi i programmi e documentare le differenze osservate. Criterio proposto: non introdurre passaggi obbligatori o cambi di contesto aggiuntivi senza una ragione documentata di accessibilità, conformità GNOME o sicurezza dei dati. I test automatizzati verificano il comportamento; prove manuali con autori e review HIG verificano la qualità dell’interazione. Non assegnare punteggi soggettivi inventati né dichiarare superata una prova non svolta.

### 18.3 Continuous Integration e Continuous Delivery (CI/CD)

La CI/CD è parte del prodotto fin dal primo incremento, non un'attività finale. GitHub Actions è la scelta proposta per il repository GitHub del progetto. Ogni modifica deve essere verificabile localmente con gli stessi comandi della CI e ogni merge deve rispettare i quality gate. Si adottano pipeline mantenute nel repository, modificabili e revisionabili come codice. Il ramo principale deve rimanere compilabile e testabile; il completamento di un gate non dimostra da solo la conformità HIG o la qualità dell'interazione.

| ID | Requisito | Verifica di accettazione |
|---|---|---|
| CI-01 | Workflow versionati e documentati dal bootstrap: pull request, push su main, verifiche periodiche di sicurezza/regressione e tag di release. Versioni Rust, runtime GNOME e tool coerenti con il Flatpak, Cargo.lock committato, build con `--locked` e dipendenze fissate. | Una checkout pulita può eseguire i controlli documentati; i log identificano commit, toolchain e ambiente. |
| CI-02 | Quality gate su ogni PR: formattazione (`cargo fmt --all -- --check`), Clippy (`cargo clippy --locked --all-targets -- -D warnings`, esteso ai workspace/features applicabili), compilazione, test unitari/integration/doctest e validazione risorse e metadati. I comandi esatti seguono la struttura Cargo effettiva. | Errori, warning Clippy e test fallenti impediscono il merge; nessuna soppressione indiscriminata dei warning o dei test. |
| CI-03 | TDD e regressioni: test dominio senza GTK; fixture Markdown, Unicode, import/export, undo, conflitti e crash; test UI automatizzati per editing e focus con tastiera, più test d'integrazione nel Flatpak. | Ogni bug corretto ha un test riproducibile, salvo eccezione motivata; i test usano dati sintetici e non richiedono credenziali reali o servizi a pagamento. |
| CI-04 | Misurazione coverage con report per PR e branch principale (strumento candidato `cargo-llvm-cov`); baseline per moduli, divieto di regressioni ingiustificate nelle aree critiche e soglie concordate dopo misure iniziali. Review della qualità dei test, separazione delle responsabilità e complessità del codice. | Report consultabile, modifiche prive di test motivate; soglie e eccezioni tracciate. La coverage non sostituisce test significativi o code review. |
| CI-05 | Build e smoke test del Flatpak su ogni PR che può influenzarlo (o su tutte le PR per semplicità), con gate obbligatorio sempre riportato. Compilazione offline dopo il recupero delle sorgenti, validazione manifest, AppStream, desktop entry e permessi; installazione e avvio in ambiente isolato. | Artefatto installabile e log disponibili; verifica fallisce se il pacchetto non si avvia, contiene metadati invalidi o richiede tool di sviluppo. |
| CI-06 | Audit di vulnerabilità e licenze (candidati `cargo audit`, `cargo deny`), inventario/SBOM anche per librerie native, font, dizionari e asset. Aggiornamenti dipendenze via PR (candidato Dependabot), pin delle GitHub Actions esterne a SHA completo, token a privilegi minimi; nessun segreto di release esposto alle PR non fidate. | Vulnerabilità bloccanti e licenze incompatibili impediscono la release; eccezioni motivate, a scadenza, approvate e verificabili. |
| CI-07 | Protezione main tramite ruleset/branch protection secondo disponibilità GitHub: merge via PR con status check obbligatori sul commit da integrare, review secondo ruolo e disponibilità del team, niente bypass ordinari, force push o cancellazione del ramo protetto. | Provare che un check rosso o mancante impedisce il merge. Se il piano non supporta i controlli richiesti, documentare il limite e adottare un gate equivalente prima del rilascio. |
| CI-08 | Continuous Delivery: da main verde produrre build di sviluppo installabili come artefatti; per tag di versione SemVer approvati e provenienti da main verificata, eseguire tutti i gate di release e generare Flatpak, sorgenti/manifest di build, note, checksum e inventario dipendenze. Isolare i canali di test da quello stabile. | Versione e commit coerenti; gli artefatti distribuiti corrispondono alla sorgente verificata, con provenienza e controlli d'integrità; build fallita non diventa release. |
| CI-09 | Pubblicazione stabile controllata, con approvazione esplicita, senza deployment automatico di ogni commit. Se Flathub viene adottato, seguire il suo workflow di review/build/pubblicazione, non aggirarlo. Verificare installazione pulita, upgrade dalla release precedente, compatibilità/migrazione dei dati e recovery; test per ogni architettura dichiarata supportata. | Nessuna pubblicazione con gate fallito; documentare procedura di fix/rollback compatibile con i dati salvati, senza promettere downgrade sempre sicuri. |
| CI-10 | Documentare comandi locali, struttura test, risultati, gestione failure e processo di release in `DEVELOPMENT.md` o documenti collegati. Test manuali HIG, keyboard-only, Orca, Wayland/portali e tipografia completano i gate automatici; registrare esiti e responsabilità, senza dichiarare test mai eseguiti. | Checklist di PR/release e matrice requisiti-test aggiornate; guasti diagnosticabili; approvazione release subordinata agli esiti manuali obbligatori. |

**Pipeline proposta:**

| Evento | Controlli e risultato |
|---|---|
| Pull request | fmt, Clippy, build, unit/integration, regressioni, test keyboard-only automatizzabili, coverage, audit e build Flatpak con smoke test; report allegati. |
| Push su main | Ripetizione dei gate pertinenti, artefatto Flatpak di sviluppo e tracciabilità del commit. |
| Verifica periodica | Audit aggiornato, regressioni estese, benchmark, verifica runtime e dipendenze; apertura/segnalazione dei problemi. |
| Tag di release | Suite completa, validazioni Flatpak, sicurezza, export, dati e accessibilità; esiti manuali registrati; artefatti, checksum, release notes; pubblicazione soltanto dopo approvazione. |

I test UI possono usare un ambiente grafico virtuale appropriato per la CI e input reali da tastiera; non sostituire i test di navigazione con la sola invocazione programmatica delle azioni. La verifica manuale su GNOME Wayland e in sandbox reale resta necessaria per ciò che il runner non riproduce. I gate più pesanti possono essere parallelizzati o eseguiti nel ramo principale e prima del rilascio secondo un piano documentato, ma non possono essere omessi se obbligatori. Le soglie numeriche di coverage, i runner, le versioni degli strumenti e le modalità di firma/attestazione sono decisioni tecniche ancora da validare.

## 19. Piano di sviluppo e criteri di completamento

### 19.1 Spike obbligatori prima dell'implementazione estesa

| Spike | Obiettivo | Esito richiesto |
|---|---|---|
| SP-01 | Editor GTK WYSIWYG e manoscritto continuo multi-file; IME, tag, formattazione e Undo | Editing naturale, scorrimento e selezione intercapitolo, split/merge via tastiera, round-trip e clipboard nativi, salvataggio incrementale. Misurare su manoscritto realistico. Priorità tecnica iniziale: non assumere che GtkTextTag o un singolo buffer bastino. |
| SP-02 | Dialetto Markdown e AST completo | Tutti gli elementi NEO rappresentabili, incluso script e LitRPG; fixture e test semantici. |
| SP-03 | Flatpak Document Portal e I/O durevole | Accesso persistente a directory, atomic rename, sync esterna e crash recovery. |
| SP-04 | Spelling multilingue nativo e dizionario italiano | Verifica in sandbox offline, licenze e suggerimenti. |
| SP-05 | Rendering paginato ibrido GTK/Pango/Rust + Typst (approvato) | PAG-01…05: editing multipagina e intercapitolo, IME, Orca, capilettera, note, due pagine, reflow incrementale su 150.000 parole, anteprima/PDF, script e KDP, font embedding, Flatpak offline. Insieme a SP-01 prima dell’implementazione estesa; nessun esito ancora validato. |
| SP-06 | Cards raggruppate e DnD GTK | Layout ROW-01…06, multiselezione, lasso, accessibilità e drop semantico; equivalenti da tastiera. |
| SP-07 | Export/import interoperabile | DOCX/EPUB/FDX/Fountain/PDF e fixture ricche, perdita zero per elementi supportati. |
| SP-08 | Servizi opzionali in sandbox | TTS, lookup, email allegati, secret store, cover provider opt-in. |

SP-01 è il primo spike tecnico prioritario (dopo l’eventuale bootstrap minimo), poiché la continuità del manoscritto è il rischio decisivo per l’esperienza d’uso. Se uno spike non supera i criteri, modificare l'implementazione candidata, non rimuovere unilateralmente la funzionalità.

### 19.2 Incrementi (tutti necessari per la release di parità)

1. Bootstrap Rust/GTK/Libadwaita/Flatpak, CI/CD (quality gate e protezione main prima dei merge ordinari), i18n, app ID provvisorio e dominio; primo smoke test e percorso keyboard-only.
2. Storage durevole, Markdown/AST, libro/libreria, editing base, capitoli e titoli; test early.
3. Outline List/Cards con righe per capitolo, note/placeholder/footnotes/Darlings, undo e snapshot.
4. Tipografia, modalità pagina/focus/Vim/LitRPG, spelling multilingue, ricerca, goals/sprints, TTS.
5. Pseudonimi, antologie, copertine e servizi opzionali; screenplay completo.
6. Import/export, impaginazione professionale, KDP, compatibilità, sicurezza e release.
7. Audit finale di parità su sorgenti/test baseline, test manuali comparativi, correzioni, validazione Flatpak e HIG.

Le fasi possono sovrapporsi dopo gli spike, ma nessuna funzione della parità è relegata a una futura versione indefinita. Il prototipo non è il rilascio stabile.

### 19.3 Definition of Done

Per ogni incremento: test TDD/regressione, review Clean Code/SOLID/SLAP, percorsi da tastiera e documentazione aggiornati, gate CI obbligatori verdi prima del merge. Per la release di parità: tutti i requisiti obbligatori implementati e verificati con test associati; matrice di parità completata senza funzioni mancanti non approvate; test di regressione Markdown e data safety verdi; build Flatpak installabile; HIG, accessibilità e fluidità dei flussi E2E-15/16 verificate manualmente; export validati; cataloghi lingua e dizionari verificati; documentazione del formato, guida utente e licenze pubblicate. Nessun problema noto di perdita dati aperto. Copertura integrale delle azioni da tastiera (KEY-01…08), E2E-17/18 completati, quality gate e artefatti di release verificati (CI-01…10), approvazione esplicita della pubblicazione stabile. Ogni deviazione richiede ADR e approvazione esplicita del committente.

## 20. Decisioni architetturali e rischi

| ID | Decisione / rischio | Proposta o mitigazione |
|---|---|---|
| ADR-01 | Licenza finale, App ID e identità grafica. | Nome Stesura confermato; GPL-3.0-only; App ID provvisorio `io.github.paolo_santucci.Stesura`, da confermare prima della pubblicazione; due icone candidate in `design/icons`, nessuna scelta definitiva. Verifica formale delle omonimie/marchi ancora aperta. |
| ADR-02 | Dialetto Markdown per elementi non standard; formato delle sceneggiature. | Sceneggiature in Fountain con sidecar TOML (decisione 15/12); convenzione per Shot in SP-02. Dialetto narrativo da prototipare e congelare dopo round-trip; no HTML canonico. |
| ADR-03 | Approvata l’architettura editing GTK/Pango, layout Rust e GTK/GSK. | Widget paginato dedicato con `GtkTextBuffer` condiviso adottato dopo lo spike; `GtkTextTag` escluso per la paginazione. Restano aperti modello Undo, mapping, IME completo e testo accessibile (SP-01, SP-05). |
| ADR-04 | Formato manifest TOML e anchor strategy. | Test con editing esterno, conflitti, note e migrazioni; confermare. |
| ADR-05 | Approvato Typst per composizione editoriale, anteprima e PDF. | Restano da validare API/processo, font, licenze, packaging, coerenza e standard KDP con golden PDF (SP-05). |
| ADR-06 | Portali e accessi persistenti a cartelle, rete facoltativa, TTS e lookup. | Validare Flatpak reale; eventuali permessi aggiuntivi solo motivati. |
| ADR-07 | Migrazione NEO completa. | Inclusa nella 1.0 (decisione 15/12, IMP-04); preservare sorgenti e segnalare campi non importabili. |
| ADR-08 | Pubblicazione Flathub e architetture; runtime GNOME minimo. | GNOME 50 ed estensione SDK Rust stabile scelti in via provvisoria al bootstrap; pin completo dell’SDK e architetture da confermare. |
| ADR-09 | Titolo di racconto mono-capitolo e layout continuazioni Cards. | Risolto (decisione 15/12): TIT-06 approvato; continuazioni rientrate (§6.1). |
| ADR-10 | Servizio generazione copertine e uso dell’intelligenza artificiale. | Compatibilità OpenAI facoltativa come NEO; eventuali provider alternativi non richiesti. Nessuna IA genera o riscrive il testo del manoscritto (visione, NG3). Per la 1.0 l’unico uso dell’IA sono le copertine dipinte (COV-03), con consenso esplicito e chiave dell’autore. |
| ADR-11 | Traduzioni e dizionari. | IT/EN primi test, tutte le lingue baseline per parità; revisione di italiano e inglese, altre lingue dichiarate se tradotte con l’aiuto della macchina (decisione 26/12); verifica licenze. |
| ADR-12 | Strumenti CI/CD, runner grafici, soglie coverage, policy review e release. | GitHub Actions proposta; validare disponibilità ruleset, test UI/headless e Flatpak reale; fissare soglie sulla baseline, attestazioni e canale stabile al bootstrap. |
| ADR-13 | Mappa scorciatoie, navigazione tra regioni e test keyboard-only. | HIG e GTK come riferimento; verificare conflitti IME/Vim/desktop, azioni equivalenti al drag-and-drop e focus nello spike. Il requisito di copertura integrale non è in discussione. Conflitti noti da risolvere e documentare: Ctrl+S (HIG: Salva; qui snapshot manuale, coerente con l’autosave), Ctrl+E per l’email bozza (HIG propone Ctrl+M per invio/condivisione), Ctrl+; per lo spellcheck (sul layout italiano «;» richiede Maiuscolo), Tab nell’editor per elementi di sceneggiatura, Outline e LitRPG (Ctrl+Tab per uscire dal testo, come `GtkTextView`), Ctrl+Shift+P usato nello spike (HIG: anteprima di stampa). Find & Replace segue Ctrl+F / Ctrl+H. Decisioni 16/12: F9 e Shift+F9 per i pannelli BOOK e MARGIN; Ctrl+? apre la finestra standard delle scorciatoie (nessuna sovrimpressione tenendo premuto Ctrl); niente scorciatoie con Alt (riservato ai tasti di accesso e alla navigazione HIG, per esempio Alt+↑), quindi il riordino usa Shift+Ctrl+↑/↓ (solo con il focus nel pannello). Navigazione (UX-17): Ctrl+Pagina su/giù per i capitoli, Ctrl+J / Shift+Ctrl+J per i placeholder, Ctrl+L per Vai a. Scartati perché già occupati: Ctrl+Shift+↑/↓ (estensione della selezione per paragrafo in `GtkTextView`), Ctrl+Alt+↑/↓ (cambio spazio di lavoro in GNOME; è anche la scorciatoia Linux di NEO per i capitoli), Alt+Shift+↑/↓ (Alt vietato dalla HIG; Alt+Shift è un comune cambio di layout). |
| ADR-14 | Portabilità del core e modularità delle funzionalità. | Approvate (decisione 15/12): core portabile senza GTK/GIO (§16.3), funzionalità indipendenti attivabili a runtime ed escludibili in compilazione (§13.1). Linux è per ora l’unica piattaforma supportata; versioni per altre piattaforme (mobile, macOS) non sono un requisito ma restano possibili. |

Rischi maggiori: editor WYSIWYG con round-trip, impaginazione tipografica nativa, recovery multi-file nella sandbox, interoperabilità DOCX/EPUB/FDX, e copertura linguistica. Questa specifica non afferma che tali spike siano già riusciti.

### 20.1 Questioni aperte da chiarire prima del congelamento

| ID | Questione | Requisiti |
|---|---|---|
| Q-01 | In parte risolta il 26/12: un’elisione è una parola; contano capitoli, prologo ed epilogo, non pagine editoriali, titoli delle parti e note a piè di pagina. Restano aperti parole con trattino, numeri e box LitRPG. | GOA-01, GOA-03, TIT-05 |
| Q-02 | Risolta: il giorno comincia alle 4:00 ora locale (decisione 26/12); ogni dispositivo scrive un file proprio e le parole di un giorno sono la somma dei file (assunzione del 27/12, Milestone 14). | GOA-01…03, STO-07 |
| Q-03 | Ambito e durata della cronologia Undo: una per libro attraverso tutte le viste? Sopravvive al riavvio? | STO-10, DOC-07 |
| Q-04 | Risolta il 26/12: nella 1.0 una finestra e un libro alla volta. | UX-01, STO-04 |
| Q-05 | Risolta nel lane 13-G, salvo l’ultimo punto. Backup nella libreria, cartella modificabile (26/12). Il nome dello ZIP porta un identificativo del dispositivo e ogni dispositivo ruota solo i propri; la cartella di uno snapshot porta l’ora UTC e un codice casuale. Resta aperta la protezione degli snapshot, che per STO-06 sono esclusi dal backup: una copia della cartella della libreria li comprende. | STO-06…08, STO-11 |
| Q-06 | Rilevamento dei file di conflitto degli strumenti di sincronizzazione (es. `*.sync-conflict-*` di Syncthing). | STO-05, STO-11 |
| Q-07 | Risolta il 26/12: nessuna stampa diretta; si esporta il PDF e si stampa dal visualizzatore. | §12, KEY-07 |
| Q-08 | Risolta il 28/12: Look Up apre la parola su Wiktionary, nella lingua del libro dove quell’edizione esiste, nel browser tramite portale. | LNG-07, PKG-06 |
| Q-09 | Log e diagnostica: posizione, condivisione per segnalazioni, esclusione del testo del manoscritto oltre ai segreti. | SEC-01 |
| Q-10 | Formato della guida utente (Mallard/Yelp con F1 o altro). | UX-10, §19.3 |
| Q-11 | In parte risolta il 26/12: sei font del corpo (EDT-04). Restano capilettera, monospazio, sceneggiatura e la verifica delle licenze. | EDT-04, SCR-01, SEC-02 |
| Q-12 | Hardware di riferimento e budget numerici: latenza misurata sul manoscritto continuo da 150.000 parole, apertura, scorrimento, reflow, memoria, tempo di avvio, soglie di coverage. | NFR-01, NFR-02, PAG-03, CI-04 |
| Q-13 | Matrice di parità NEO e inventario delle azioni da tastiera: formato, posizione nel repository e responsabile; una riga per azione/opzione NEO con file sorgente al commit di baseline, ID requisito, ID test e stato. | §1.3, KEY-08, §19.3 |
| Q-14 | Codici lingua: «pt» in LNG-01 indica presumibilmente pt-BR. RTL in NFR-04: nessuna lingua baseline è RTL. | LNG-01, NFR-04 |
| Q-15 | Risolta il 15/12: note di rilascio nel dialogo About, nessun dialogo What's New (UX-10). | UX-08, UX-10 |
| Q-16 | Collocazione della milestone UAT, oggi definita solo in `docs/IMPLEMENTATION.md`. | §19 |

### 20.2 Possibili evoluzioni future (non requisiti della 1.0)

Elencate per non precluderle nell’architettura; nessuna è richiesta per la 1.0 e ognuna dovrà rispettare §1.0 e l’ordine D1…D6.

- Scelta dei moduli durante l’onboarding del primo avvio, mai per singolo libro (visione, B2).
- Usi dell’IA fuori dal testo, sempre su consenso e con chiave dell’autore, per esempio brainstorming o revisione critica (visione, NG3). La generazione o riscrittura del manoscritto resta esclusa.
- Pagina pubblica «Finished with Stesura» collegata dall’About, per conoscere i libri completati senza telemetria (visione, S1).
- Dashboard di progetto: oggi escluse dal principio «Invisible complexity» (§1.2); da valutare solo se non violano D3.
- Interfacce per altre piattaforme (§16.3).

## 21. Tracciabilità rispetto a NEO e fonti

Le fonti primarie sono state consultate nel repository. La baseline è ancorata al commit indicato, non alla roadmap futura. La documentazione talvolta è arretrata rispetto al codice (ad es. lingua greca nel registro spellcheck, titoli capitolo, snapshot e manuscript format già implementati); in caso di discrepanza il codice della baseline ha precedenza per definire il comportamento corrente.

| Area | Fonte NEO | Requisiti |
|---|---|---|
| Filosofia e libreria | [README.md](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/README.md), [TUTORIAL.md](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/TUTORIAL.md), `app/shelf.js` (inventario documentato) | UX, LIB, COV, BND |
| Invarianti, features, cards, script, LitRPG, snapshot, stampa, storage | [AGENTS.md](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/AGENTS.md) | OUT, SCR, EDT, STO, EXP, OPT |
| Titoli e tipi capitolo | [app/editor.js](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/app/editor.js), [app/core.js](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/app/core.js) | DOC, TIT |
| Cards, Darlings, note, navigazione | [app/cards.js](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/app/cards.js), `app/nav.js`, `app/footnotes.js`, `app/undo.js` | OUT, ROW, NOT, STO |
| Menu, feature flags, scorciatoie | `main.js`, `app/menu.js`, `app/core.js`, `app/options.js` | UX, EDT, OPT, EXP |
| Lingue e convenzioni | [TRANSLATING.md](https://github.com/paolo-santucci/neo/blob/f559fd1f0cb9189ce62126b96967d0f5be3307dd/TRANSLATING.md), `main.js` (`SPELL_LANGUAGES`), `app/spellcheck.js`, `app/typing-rules.js` | LNG, GOA, EDT |
| Export e TOC | `app/export.js`, AGENTS sezioni Manuscript Format e Paperbacks, menu in `main.js` | EXP, BND, DOC |
| Test e build esistenti | `package.json`, inventario `scripts/` della baseline | E2E, STO, PKG |

Riferimenti di progetto (da applicare e verificare rispetto al runtime scelto): [GNOME HIG](https://developer.gnome.org/hig/), [GTK 4](https://docs.gtk.org/gtk4/), [Libadwaita](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/), [Flatpak](https://docs.flatpak.org/), [CommonMark](https://spec.commonmark.org/).

Riferimenti aggiunti v0.3: [GNOME HIG Keyboard](https://developer.gnome.org/hig/guidelines/keyboard.html), [Standard Keyboard Shortcuts](https://developer.gnome.org/hig/reference/keyboard.html), [Pointer & Touch](https://developer.gnome.org/hig/guidelines/pointer-touch.html), [GitHub rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets), [GitHub Actions secure use](https://docs.github.com/en/actions/reference/security/secure-use), [Flatpak CI integration](https://docs.flatpak.org/en/latest/flatpak-devel.html).

Riferimenti UX v0.5 (§1.0): Jef Raskin, *The Humane Interface: New Directions for Designing Interactive Systems*, Addison-Wesley, 2000 ([O'Reilly](https://www.oreilly.com/library/view/humane-interface-the/0201379376/)); Mihaly Csikszentmihalyi, *Flow: The Psychology of Optimal Experience*, Harper & Row, 1990; Mark Weiser e John Seely Brown, [*Designing Calm Technology*](https://calmtech.com/papers/designing-calm-technology), Xerox PARC, 1995; Amber Case, *Calm Technology: Principles and Patterns for Non-Intrusive Design*, O'Reilly, 2015; Jakob Nielsen, [*Progressive Disclosure*](https://www.nngroup.com/articles/progressive-disclosure/), Nielsen Norman Group, 2006; Stuart K. Card, Thomas P. Moran, Allen Newell, «The Keystroke-Level Model for User Performance Time with Interactive Systems», *Communications of the ACM* 23(7), 1980, pp. 396–410, [doi:10.1145/358886.358895](https://doi.org/10.1145/358886.358895); Paul M. Fitts, «The information capacity of the human motor system in controlling the amplitude of movement», *Journal of Experimental Psychology* 47(6), 1954, pp. 381–391 ([PubMed](https://pubmed.ncbi.nlm.nih.gov/13174710)); W. E. Hick, «On the rate of gain of information», *Quarterly Journal of Experimental Psychology* 4(1), 1952, pp. 11–26; [GNOME HIG, Design Principles](https://developer.gnome.org/hig/principles.html).

Riferimenti tecnici v0.4: [Pango Layout](https://docs.gtk.org/Pango/class.Layout.html), [GTK Snapshot](https://docs.gtk.org/gtk4/class.Snapshot.html), [Typst](https://typst.app/docs/), [Typst source](https://github.com/typst/typst).

**Limiti della ricognizione:** sono stati letti README, tutorial, AGENTS, traduzioni e le principali aree di codice citate, non eseguiti tutti i test né provato NEO interattivamente. La copertura è un inventario funzionale ampio ma non una certificazione di equivalenza di ogni micro-comportamento. Prima di dichiarare la parità, confrontare ogni azione e fixture del repository fissato, inclusi menu contestuali e opzioni rare. Le proposte tecniche non validate sono esplicitamente marcate. Nessuna modifica al repository NEO è stata effettuata.

## Appendice A. Glossario

| Termine | Significato in Stesura |
|---|---|
| Darlings | Archivio dei passaggi tagliati dal manoscritto, con provenienza; restano leggibili e ripristinabili (NOT-04…06). Vi confluisce anche il testo di elementi eliminati. |
| Loose cards | Card fuori dal manoscritto: idee, sezioni, capitoli o scene parcheggiati nel pannello LOOSE CARDS; non contano nelle parole e possono rientrare (OUT-07). |
| Ghost note | La nota della card di una sezione, mostrata come paragrafo grigio nel manoscritto dove la sezione non ha ancora testo; non entra nel testo né negli export (OUT-08). |
| Walking note | Quando si inizia a scrivere sopra una ghost note, la nota segue il testo una riga sotto la digitazione finché l’autore non sceglie Dismiss (OUT-08). |
| Side cards | Card del capitolo corrente e delle sue sezioni in cima al pannello MARGIN, che seguono la sezione in cui si trova il cursore (OUT-08). Nell’interfaccia il gruppo si intitola «Sezioni» / “Sections”, mai «schede» (decisione 26/12). |
| Struttura (Structure) | Nome nell’interfaccia della vista Outline, che contiene la Scaletta (List) e la Bacheca (Cards). |
| Scaletta (Outline) | Nome nell’interfaccia della List: capitoli e sezioni in elenco, sempre presente (OUT-04). |
| Bacheca (Corkboard) | Nome nell’interfaccia delle Cards, funzione opzionale (OUT-02, ROW-01…06). |
| Traccia (Sketch) | Nome nell’interfaccia della nota di un capitolo o di una sezione, uguale in ogni vista. Quella di una sezione è anche in grigio sulla pagina (ghost note) e si modifica nel pannello MARGIN (OUT-08); quella del capitolo non compare sulla pagina. Campo vuoto: «Che cosa succede in questa sezione?» / “What happens in this section?”. Nomi approvati dal committente il 25 e 26/12. |
| BOOK | Pannello di utilità sinistro (F9): struttura del libro, capitoli con le loro note e card delle sezioni del capitolo corrente (UX-14). |
| MARGIN | Pannello di utilità destro (Shift+F9): marginalia del capitolo corrente, cioè placeholder aperti, Darlings tagliati da quel capitolo e, con Cards attiva, le side cards; nell’Outline, le loose cards (UX-14). |
| Placeholder / sticky | Nota ancorata a un punto del testo, inserita al cursore, elencata e risolvibile; non esce negli export (NOT-02). |
| Pantser / plotter | Autore che scrive senza scaletta / che pianifica prima; all’onboarding decide se un nuovo libro apre il manoscritto o l’Outline (LIB-01). |
| Flush paragraph | Paragrafo senza rientro della prima riga (Shift+Enter, EDT-03). |
| Brighter Interface | Due preferenze NEO che rendono l’interfaccia più luminosa: una per scrittura e libreria, una per Outline, Note e Darlings (UX-06). |
| Stanza progressi | «Progress room» di NEO, aperta dal contatore di parole: vista con grafico degli ultimi 30 giorni, andamento verso l’obiettivo e sprint (GOA-02). |
| Box LitRPG | Blocco monospazio per schede di gioco e statistiche (EDT-10). |
| Parte | Raggruppamento di capitoli con titolo proprio, eventualmente con numerazione che riparte (DOC-04, DOC-05). |
