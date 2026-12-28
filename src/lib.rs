//! Briques : concevoir des briques et les assembler, application Android en Rust
//! tirée de Templapp (notions reprises de rBang, qui reste un exemple).
//!
//! - `gles`, `renderer`, `android` : ce qui touche à OpenGL ES et à Android ;
//! - `acces` : l'accès à tous les fichiers, demandé par JNI ;
//! - `draw`, `text`, `ui`, `widgets`, `clavier`, `shell` : l'interface (champs de
//!   saisie, clavier virtuel, panneaux), sans aucun appel OpenGL, donc testable sur
//!   n'importe quelle machine ;
//! - `math` : matrices de la 3D ;
//! - `reglages` : les réglages de l'interface dans un fichier texte ;
//! - `pilote` : le pilotage depuis Debian (Termux), par le bus d'Android ;
//! - `modele` : briques, méca (types de slots, liaisons), constructions, catalogue ;
//! - `stock` : le format interne de Briques (docs/format-interne.md), un fichier
//!   texte à sections par brique, type de slot, liaison ou construction ;
//! - `booleens`, `csg` : les opérations booléennes (boolmesh) et l'évaluation des
//!   arbres CSG ; `diagnostic` : ce qui ne va pas dans un volume ;
//! - `surface` : le pavage de l'espace de travail en cellules (le « Full flow » de
//!   Flow) ;
//! - `app` : l'application elle-même, à adapter.

pub mod acces;
pub mod android;
pub mod app;
pub mod booleens;
pub mod chanfrein;
pub mod clavier;
pub mod csg;
pub mod diagnostic;
pub mod draw;
pub mod exemples;
pub mod gles;
pub mod import;
pub mod glyphes;
pub mod glb;
pub mod lod;
pub mod maille;
pub mod math;
pub mod metrologie;
pub mod pilote;
pub mod procedure;
pub mod profil;
pub mod reseau;
pub mod tubulure;
pub mod calque;
pub mod modele;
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
