//! Briques : modèle d'application Android en Rust, tiré de Rustine.
//!
//! - `gles`, `renderer`, `android` : ce qui touche à OpenGL ES et à Android ;
//! - `acces` : l'accès à tous les fichiers, demandé par JNI ;
//! - `draw`, `text`, `ui`, `widgets`, `clavier`, `shell` : l'interface (champs de
//!   saisie, clavier virtuel, panneaux), sans aucun appel OpenGL, donc testable sur
//!   n'importe quelle machine ;
//! - `math` : matrices de la 3D ;
//! - `reglages` : les réglages de l'interface dans un fichier texte ;
//! - `pilote` : le pilotage depuis Debian (Termux), par le bus d'Android ;
//! - `app` : l'application elle-même, à adapter.

pub mod acces;
pub mod android;
pub mod app;
pub mod clavier;
pub mod draw;
pub mod gles;
pub mod math;
pub mod pilote;
pub mod reglages;
pub mod renderer;
pub mod shell;
pub mod text;
pub mod ui;
pub mod widgets;
