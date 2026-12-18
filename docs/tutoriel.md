# Construire des APK Android en Rust, sur Android, avec Termux

Ce tutoriel part d'une tablette ou d'un téléphone Android et arrive à un APK
installé, construit sur l'appareil lui-même : pas d'ordinateur, pas d'Android
Studio, pas de SDK ni de NDK à installer. Il prend Briques comme exemple, puis
montre comment en faire votre propre application.

## Le principe

Termux est un environnement Linux qui tourne comme une application Android. Son
compilateur Rust est **natif Android** : ce qu'il produit est déjà une
bibliothèque Android, il n'y a rien à « cross-compiler ». Il reste à l'emballer
dans un APK, avec les outils d'Android que Termux fournit aussi :

| Étape | Outil | Ce qu'elle produit |
| --- | --- | --- |
| 1. Compilation Rust | `cargo` | `libbriques.so`, la bibliothèque native |
| 2. Empaquetage | `aapt` | un APK contenant le manifeste et les ressources (icônes) |
| 3. Code Java (s'il y a un dossier `java/`) | `javac` puis `d8` | `classes.dex` |
| 4. Assemblage | `zip` | la bibliothèque et le `.dex` ajoutés à l'APK |
| 5. Alignement | `zipalign` | l'APK aligné, exigé par Android |
| 6. Signature | `apksigner` | l'APK signé, installable |

Le script `build.sh` de Briques fait ces six étapes.

L'application n'a pas d'activité Java : elle utilise `android.app.NativeActivity`,
fournie par Android, qui charge la bibliothèque Rust et lui passe la main. Les API
d'Android (fenêtre, entrées tactiles, OpenGL ES) sont appelées directement depuis
Rust. Les bibliothèques du système (EGL, OpenGL ES) sont chargées à l'exécution avec
`dlopen` : rien n'est lié à la compilation. Le seul code Java de Briques est le
récepteur du pilotage (`java/fr/s1pierro/briques/Pilote.java`).

## 1. Installer Termux

Installez Termux depuis [F-Droid](https://f-droid.org/packages/com.termux/) ou
depuis les [versions GitHub](https://github.com/termux/termux-app/releases). La
version du Play Store est ancienne et ne reçoit plus les paquets à jour.

Ouvrez Termux, puis mettez-le à jour :

    pkg update && pkg upgrade

Pour que Termux voie le stockage partagé (`/sdcard`), lancez une fois :

    termux-setup-storage

et acceptez l'autorisation.

## 2. Installer la chaîne de construction

    pkg install rust aapt apksigner zip unzip curl git openjdk-21 d8

- `rust` : `cargo` et `rustc`, natifs Android ;
- `aapt` : l'empaqueteur d'Android, avec `zipalign` ;
- `apksigner` : la signature ;
- `openjdk-21` : `keytool` (pour créer la clé de signature) et `javac` ;
- `d8` : convertit les classes Java en `.dex` ;
- `zip`, `unzip`, `curl`, `git` : utilitaires.

Vérifiez :

    cargo --version && aapt version && apksigner --version && d8 --version

## 3. Construire Briques

    cd ~
    git clone https://github.com/s1pierro/briques
    cd briques
    bash build.sh

La première fois, deux choses se font une seule fois :

- **`android.jar`**, la définition de l'API Android dont `aapt` et `javac` ont
  besoin, est téléchargé depuis le dépôt officiel de Google (≈ 50 Mo) et placé
  dans le dossier. Le script le cherche aussi dans les projets voisins
  (`../*/android.jar`) : un seul téléchargement sert à tous vos projets.
- **Une clé de signature de debug** est créée dans
  `~/.android/debug.keystore`. Gardez-la : Android refuse de mettre à jour une
  application signée avec une autre clé.

La compilation Rust prend quelques minutes la première fois, quelques secondes
ensuite. L'APK est produit dans `dist/briques.apk`.

> **Pourquoi la compilation a lieu dans `~/.cache/rust-apk/`** : rien ne peut
> s'exécuter depuis le stockage partagé (`/sdcard`), or `cargo` lance les
> scripts de build des dépendances. Le script place donc la compilation dans le
> dossier de Termux. Vos sources, elles, peuvent rester sur `/sdcard`, où un
> gestionnaire de fichiers ou un éditeur les voit. Pour la même raison, lancez
> toujours `bash build.sh`, jamais `./build.sh`.

## 4. Installer l'APK

Depuis Termux :

    bash build.sh install

ouvre l'installeur d'Android sur l'APK construit (la commande `termux-open`
vient du paquet `termux-tools`, normalement déjà présent). Sinon, copiez l'APK
sur le stockage partagé et ouvrez-le depuis un gestionnaire de fichiers :

    cp dist/briques.apk /sdcard/Download/

Android demande d'autoriser l'installation depuis une source inconnue : l'APK
est signé avec une clé de debug, pas par une boutique.

Au premier lancement, Briques demande l'accès à tous les fichiers : ses réglages
vivent alors dans `/sdcard/Briques/interface.txt`.

## 5. Vérifier sans construire d'APK

Le compilateur de Termux tournant sur Android, les tests s'exécutent
directement :

    cargo test

L'interface de Briques (widgets, panneaux, clavier) ne fait aucun appel OpenGL :
elle est testée sans écran. Pour une vérification rapide :

    cargo check

`examples/apercu.rs` dessine l'interface hors écran, sur le processeur graphique
de l'appareil, et en écrit des images PPM dans un dossier :

    cargo run --example apercu -- /sdcard/Download/apercu

## 6. Faire sa propre application à partir de Briques

Copiez le dossier, puis renommez l'application.

1. **`Cargo.toml`** : le nom de la crate, qui devient celui de la bibliothèque
   (`libmonapp.so`).

       [package]
       name = "monapp"

2. **`AndroidManifest.xml`** : l'identifiant du paquet (unique sur l'appareil),
   le nom affiché, le nom de la bibliothèque (celui de la crate) et la classe du
   récepteur de pilotage.

       package="fr.exemple.monapp"
       android:label="Mon app"
       <meta-data android:name="android.app.lib_name" android:value="monapp" />
       <receiver android:name="fr.exemple.monapp.Pilote" … />

3. **Le récepteur de pilotage** (`java/fr/s1pierro/briques/Pilote.java`) :
   déplacez-le dans le dossier de votre paquet (`java/fr/exemple/monapp/`),
   changez sa ligne `package` et son `System.loadLibrary("monapp")`. La fonction
   Rust qu'il appelle porte le nom du paquet et de la classe :
   `Java_fr_s1pierro_briques_Pilote_commande` (dans `src/pilote.rs`) devient
   `Java_fr_exemple_monapp_Pilote_commande`. Sans pilotage, supprimez le dossier
   `java/`, le récepteur du manifeste, le module `pilote`, et passez
   `android:hasCode` à `false`.
4. **`src/reglages.rs`** : `DOSSIER`, le dossier de l'application dans le stockage
   partagé ; **`src/android.rs`** : la balise du journal (`log`).
5. **`res/`** : l'icône (`drawable/ic_foreground.xml`, un dessin vectoriel) et sa
   couleur de fond (`values/colors.xml`).

Puis `bash build.sh`. Le reste du script se règle tout seul : il lit le nom de
la crate dans `Cargo.toml`.

### Ajouter un panneau

Tout se fait dans `src/app.rs` : une variante dans `enum Panneau`, une entrée dans
`PANNEAUX` (son côté, l'icône de sa pastille, son titre), et son contenu dans
`App::contenu_panneau`. La barre du bas lui donne sa pastille.

### Ce qu'il faut savoir en écrivant le code

- **Le point d'entrée** est `ANativeActivity_onCreate` (`src/android.rs`) : il
  reçoit l'activité et branche les rappels (fenêtre créée, entrées, reprise…).
  Le rendu tourne dans son propre thread, qui dort tant qu'il n'y a rien à
  redessiner.
- **JNI à la main** : pour appeler Java (autorisation d'accès aux fichiers,
  batterie), `src/acces.rs` prend les fonctions JNI dans leur table, à leur rang
  fixé par `jni.h`. Un thread créé en Rust doit s'attacher à la machine virtuelle
  avant d'appeler Java, et s'en détacher avant de se terminer, sinon Android
  arrête l'application.
- **Les bibliothèques du système** se chargent avec `dlopen` et `dlsym` : voir
  `src/gles.rs`. Ne liez jamais sur les bibliothèques de Termux (`libEGL` de Mesa,
  par exemple) : elles n'existent pas dans l'application installée.
- **Une seule dépendance** (fontdue, pour le texte). Toute dépendance pure Rust se
  compile ; celles qui demandent une bibliothèque C du système sont à éviter.
- **Les autorisations** se déclarent dans le manifeste ; celles qui demandent
  l'accord de l'utilisateur se demandent par JNI (`src/acces.rs`).

## 7. Facultatif : Claude Code dans Debian, avec la passerelle

On peut aussi faire travailler Claude Code (ou tout outil qui tourne sous
Debian) sur ces projets. Debian s'installe dans Termux avec `proot-distro`, mais
ses propres outils ne savent pas produire d'APK Android. Le dossier
[`passerelle/`](../passerelle) fournit `termux-run`, qui lance depuis Debian les
outils de Termux :

    pkg install proot-distro
    proot-distro install debian
    proot-distro login debian --bind /data/data/com.termux/files

L'option `--bind` rend visibles, depuis Debian, les outils et le dossier de
Termux. Ensuite, dans Debian, suivez [`passerelle/LISEZMOI.md`](../passerelle/LISEZMOI.md)
(installation de `termux-run`, consignes pour Claude Code, diagnostic), puis
construisez depuis le dossier d'un projet :

    termux-run bash build.sh

## 8. Piloter l'application depuis Debian

Le pilotage laisse une autre application (Debian, par Termux) commander Briques
par le bus d'Android : toucher l'écran, ouvrir les panneaux, faire des captures.
C'est ce qui permet à Claude Code d'essayer l'application avec vous, sur
l'appareil.

1. Dans Briques, panneau Interface › onglet Système, activez **« Piloter depuis
   Debian »**. Un jeton est tiré au hasard et écrit dans
   `/sdcard/Briques/pilote/jeton` ; toute commande doit le porter.
   **« Mémoriser l'armement »** garde le pilotage armé d'un lancement à l'autre ;
   sans lui, il repart désarmé à chaque lancement.
2. Depuis Debian, avec la passerelle installée, `passerelle/briques-pilote`
   envoie une commande et affiche la réponse (première ligne `ok` ou `erreur`) :

       briques-pilote ping
       briques-pilote etat
       briques-pilote toucher 40 1160
       briques-pilote capture essai

   Les captures sont écrites dans `/sdcard/Briques/pilote/captures/`.

Les commandes communes sont `ping`, `etat`, `capture [nom]`,
`toucher x y [ms]` et `glisser x1 y1 x2 y2 [ms]` (en pixels de l'écran). Celles de
l'application passent par `App::piloter` : Briques y a `panneau <nom> [oui|non]`,
`vue3d [lacet tangage distance x y z]` et `recadrer`. Une application tirée du
modèle y ajoute les siennes.

Le script appelle `/system/bin/am broadcast --user 0 …` : le `am` de Termux ne
répond pas sous proot, et sans `--user 0` Android refuse la diffusion.

## Dépannage

| Symptôme | Cause et remède |
| --- | --- |
| `Permission denied` en lançant un programme depuis `/sdcard` | Rien ne s'exécute sur le stockage partagé : lancez `bash build.sh` plutôt que `./build.sh`, et laissez `CARGO_TARGET_DIR` dans le dossier de Termux (le script s'en charge). |
| « Commandes introuvables » au début du build | Le script indique le paquet à installer avec `pkg install`. |
| Téléchargement d'`android.jar` impossible | Récupérez `platform-30_r03.zip` sur `dl.google.com/android/repository/`, extrayez `android.jar` et placez-le dans le dossier du projet. |
| « Le paquet est en conflit avec un paquet existant » à l'installation | L'application déjà installée est signée avec une autre clé (autre appareil, clé recréée) : désinstallez-la d'abord. |
| « Problème lors de l'analyse du package » à l'installation | Souvent un stockage plein : videz `~/.cache/rust-apk/<app>/debug` (il se reconstruit) et vérifiez `df -h /sdcard`. |
| L'application se ferme dès son ouverture | Lisez son journal avec `adb logcat -s Briques` (ou la balise de votre application), depuis un ordinateur ou par le débogage sans fil d'Android. Cause fréquente : `android.app.lib_name` ne correspond pas au nom de la crate. |
| `UnsatisfiedLinkError` dans le journal | La fonction Rust appelée par Java ne porte pas le nom attendu (paquet et classe), ou n'est pas marquée `#[no_mangle] pub extern "C"`. |
| Le pilote répond « Le pilotage n'est pas armé » ou « Jeton refusé » | Armez-le dans l'application ; le jeton change à chaque armement, le script le relit à chaque appel. |
| Le pilote répond « Pas de réponse » | L'application n'est pas au premier plan : son rendu est suspendu. |
