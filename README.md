# Briques

Application Android en Rust, tirée de [Templapp](https://github.com/s1pierro/templapp)
(interface tactile, panneaux, clavier, accès aux fichiers, 3D en OpenGL ES, pilotage
depuis Debian).

Télécharger : [briques-0.41.apk](https://github.com/s1pierro/briques-apk/releases/download/v0.41/briques-0.41.apk)

- Paquet : `fr.s1pierro.briques`
- Réglages : `/sdcard/Briques/interface.txt`
- Pilotage : `passerelle/briques-pilote` (jeton dans `/sdcard/Briques/pilote/jeton`)

Construire : `bash build.sh` produit `dist/briques.apk`.

Le tutoriel `docs/tutoriel.md` et la passerelle décrivent la chaîne de construction
en prenant Templapp pour exemple ; ils valent tels quels pour Briques.
