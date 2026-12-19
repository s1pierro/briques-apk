//! Briques : lire et exploiter les formats de rBang (assemblage de briques), application
//! Android en Rust tirée de Templapp.
//!
//! - `gles`, `renderer`, `android` : ce qui touche à OpenGL ES et à Android ;
//! - `acces` : l'accès à tous les fichiers, demandé par JNI ;
//! - `draw`, `text`, `ui`, `widgets`, `clavier`, `shell` : l'interface (champs de
//!   saisie, clavier virtuel, panneaux), sans aucun appel OpenGL, donc testable sur
//!   n'importe quelle machine ;
//! - `math` : matrices de la 3D ;
//! - `reglages` : les réglages de l'interface dans un fichier texte ;
//! - `pilote` : le pilotage depuis Debian (Termux), par le bus d'Android ;
//! - `json`, `rbang` : les exports de rBang (briques, méca, constructions) ;
//! - `stock` : le format interne de Briques (docs/format-interne.md), un fichier
//!   texte à sections par brique, type de slot, liaison ou construction ;
//! - `booleens`, `csg` : les opérations booléennes (boolmesh) et l'évaluation des
//!   arbres CSG de rBang ; `diagnostic` : ce qui ne va pas dans un volume ;
//! - `surface` : le pavage de l'espace de travail en cellules (le « Full flow » de
//!   Flow) ;
//! - `app` : l'application elle-même, à adapter.

pub mod acces;
pub mod android;
pub mod app;
pub mod booleens;
pub mod clavier;
pub mod csg;
pub mod diagnostic;
pub mod draw;
pub mod gles;
pub mod glyphes;
pub mod json;
pub mod math;
pub mod pilote;
pub mod rbang;
pub mod reglages;
pub mod renderer;
pub mod shell;
pub mod slots;
pub mod stock;
pub mod structure;
pub mod surface;
pub mod text;
pub mod ui;
pub mod widgets;
