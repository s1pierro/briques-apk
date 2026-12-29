//! L'application : l'espace de travail, les panneaux latéraux et, en bas de l'écran,
//! la barre de l'application avec ses pastilles, l'heure et la batterie.
//!
//! L'espace de travail est pavé de cellules (`surface`, le « Full flow » de Flow).
//! Chaque cellule a un mode de travail (`MODES`) et montre un **verse** : un monde 3D,
//! à la manière d'une scène de three.js. Une cellule montre un seul verse ; un verse
//! peut être montré par plusieurs cellules, chacune avec sa caméra. Au départ, une
//! cellule et un verse ; une cellule née d'un partage montre le même verse, dans le
//! même mode. Le nom du verse, dans la barre de la cellule, ouvre le choix du verse.
//! La cellule active (la dernière touchée, marquée d'un trait d'accent quand il y en a
//! plusieurs) reçoit la brique choisie dans le catalogue.
//!
//! Pour ajouter un panneau : une entrée dans `Panneau` et dans `PANNEAUX` (son côté,
//! son icône), puis son contenu dans `App::contenu_panneau`. La barre lui donne sa
//! pastille, la coque (`shell`) l'ouvre, le referme et partage l'écran.

use crate::clavier::{self, Clavier, Disposition, Edition};
use crate::draw::{Color, Rect};
use crate::math::{self, Mat4};
use crate::booleens::Volume;
use crate::csg::{self, Maillage};
use crate::diagnostic::{self, Diagnostic};
use crate::modele::{Arbre, Brique, Catalogue, Construction, Ddl, Etape, Instance, Repetition};
use crate::slots;
mod meca;
use meca::{CopieMeca, GesteMeca};
mod assembleur;
use assembleur::{Glisse, Selection};
mod graphe;
mod glb;
mod recette;
mod procedures;
mod calques;
mod profils;
use profils::{ChoixProfil, CopieProfil, VueProfil};
mod reseaux;
use reseaux::{ChoixReseau, CopieReseau, DoigtReseau};
mod maillages;
use maillages::CopieMaille;
mod metrologie;
use graphe::Graphe;
use crate::stock::{self, Stock};
use crate::structure::{self, Autre};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use crate::reglages::Reglages;
use crate::shell::{Layout, Shell, Side};
use crate::surface::{CelluleId, Changement, Choix, Sens, Surface};
use crate::ui::{id, sub_id, Id};
use crate::widgets::{Body, Cx, Icon, LigneArbre, Scrolls, Theme, ACCENTS};
use std::path::PathBuf;

/// Les panneaux de l'application.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panneau {
    /// Le catalogue, lu dans le stockage de Briques : les briques, la méca (types de
    /// slots, liaisons), les constructions.
    Briques,
    Meca,
    Constructions,
    /// La bibliothèque des profils 2D que reçoivent les procédures, et celle des
    /// réseaux de sommets et d'arêtes.
    Profils,
    /// La bibliothèque des aspects de faces : créer, modifier, supprimer.
    Aspects,
    /// Les réglages de l'interface : apparence, clavier, fichiers.
    Interface,
}

/// Les commandes du pilote propres à l'application (voir `App::piloter`).
pub const COMMANDES: &str = "panneau <briques|meca|constructions|profils|aspects|interface> [oui|non], panneau-defiler <briques|meca|constructions|profils|aspects> <px|haut|bas>, cellule <n>, mode <visualisation|modeleur|etapes|slots|liste des slots|assembleur|graphe|recette|nomenclature|procedures|apercu|profil|reseau|maillage>, profils (liste), profil [<id|nom|aucun>] (choisir ; sans argument : la copie de travail), profil-nouveau, profil-copier, profil-corbeille, profil-nom <nom>, profil-ferme <oui|non>, profil-point <k> [x y], profil-segment <i> [courbe|droit|inserer [mm]|c1 x y|c2 x y] (inserer : à cette distance du début du segment, au milieu sinon), profil-insertion [<i> [mm] | valider | renoncer] (l'insertion en deux temps de l'atelier), profil-noeud <k> [libre|lisse|sym|auto] (type du point), recette maj [tout | procedure|profil|reseau|maillage <id>] (copies de la brique : état, ou reprise de la bibliothèque), recette ajouter <+|-|&|^> brique <n|id|nom> (7.30 : une brique seule d'un autre verse, sa recette copiée à la fin de la chose choisie), recette exporter [n] (la chose n, sinon celle dont le titre est choisi, pas la racine, vers une brique neuve du catalogue), profil-supprimer-point <k>, profil-retirer-point <k> (avec ses deux segments, ouvert), profil-supprimer-segment <i> (ouvert : coupe le tracé, ou ouvre sa boucle), profil-pas <mm>, profil-enregistrer, profil-abandonner, profil-calques (photos de Briques/calques), profil-calque [<fichier>|aucun], profil-calque-opacite <%>, profil-calque-place x y largeur angle, profil-calque-miroir, profil-forme <cercle d | ellipse l h | rectangle l h r | oblong l h | polygone n d> [cx cy] [ajouter] (remplace le contour ; ajouter : un tracé de plus, un trou dans un contour fermé), profil-caler ax ay bx by distance [h] [o] (h : A–B horizontal, o : A sur l'origine), profil-vue [cx cy k] (cellule active, k en px/mm), profil-fond [oui|non | <%> | xz|xy|zy | renverser | section [<réseau>] | place <depart|arrivee|n|p%> | origine | slots | slot <n>] (cellule Profil active : la construction du verse en calque, son opacité, le plan où se dessine le profil — xz : x → X, y → Z, celui de l'extrusion ; xy : celui de la révolution ; zy : x → Z, y → Y —, renverser : ce plan vu de l'autre côté, Y restant en haut ; section [<réseau>] : le plan d'une section de son balayage, place <depart|arrivee|n|p%> : laquelle ; son repère), reseaux (liste), reseau [<id|nom|aucun>] (choisir ; sans argument : la copie de travail), reseau-nouveau, reseau-copier, reseau-corbeille, reseau-nom <nom>, reseau-sommet <nom|n> [x y z], reseau-arete <n>, reseau-renommer <nom> (sommet choisi), reseau-cintrage <mm> (sommet choisi), reseau-lisse [oui|non|tout] (le sommet choisi en courbe lisse, ou un coude ordinaire ; tout : tous les coudes), reseau-fond [oui|non | <%> | origine | slots | slot <n>] (cellule Réseau active : la construction du verse en calque, son opacité, son repère ; slots : la liste des slots, slot n : le slot n de cette liste vient sur l'origine du réseau), reseau-section [ajouter [% [profil [échelle [rotation]]]] | <n> <%|profil|echelle|rotation> <valeur> | retirer <n>] (les sections du balayage : à un % de la longueur du chemin, un profil, son échelle et sa rotation autour du chemin en degrés), reseau-relier <a> <b>, reseau-prolonger, reseau-couper (arête choisie), reseau-supprimer (le choisi), reseau-pas <mm>, reseau-enregistrer, reseau-abandonner, reseau-ecran (sommets et flèches à l'écran, cellule active), reseau-vue <3d|iso|xy|xz|zy> [cu cv k] (cellule active ; xy côté, xz dessus, zy face ; k en px/mm), reseau-calques (photos de Briques/calques), reseau-calque <fichier|aucun> (plan de la vue d'axe active), reseau-calque-opacite <%>, reseau-calque-place cu cv largeur angle, reseau-calque-miroir, reseau-calque-masquer [non], reseau-caler au av bu bv distance [h] [o] (coordonnées du plan), maillages (liste), maillage [<id|nom|aucun>] (choisir ; sans argument : le bilan de la copie de travail), maillage-importer <fichier.obj> [mm|cm|m|briques] (de Briques/import, dans la bibliothèque), maillage-nom <nom>, maillage-nettoyer <tout | souder [mm] | degeneres | replis | ilots [%] | trous [n] | orienter | dents | encoches [degrés] | lisser [pas] [passes] | fermer (la plus grande ouverture) | simplifier [mm]>, maillage-symetrie [chercher | aucune | <x|y|z> <mm>] (le plan de symétrie ; sans argument : le bilan), maillage-symetriser <moins|plus> (garde ce côté du plan et le reflète), maillage-enregistrer, maillage-abandonner, maillage-copier, maillage-exporter (en OBJ, mm, dans Briques/import), maillage-corbeille, maillage-brique [telle|centre|base] (une brique neuve, l'origine à cet endroit, base par défaut ; ouvert : une brique ouverte, une surface sans volume), bibliotheque-replier <profils|reseaux|maillages> [oui|non] (une section du panneau Profils, réseaux et maillages ; sans oui ni non : bascule), slots (liste), slot <n|aucun|ajouter|dupliquer|supprimer>, slot-type <n|id>, slot-position x y z, slot-tourner <x|y|z> <degrés>, slot-droit, slot-repetition <ajouter | retirer i | i n dx dy dz>, etapes (liste et diagnostics), etape <n|aucune>, valeur <nom|paramètre|deplacer|tourner|echelle> <valeurs>, enregistrer [copie], abandonner, brique-nom <nom>, brique-tags [tag, tag…] (remplace les tags de la copie de travail ; sans argument : aucun), brique-tag-ajouter <tag>, brique-famille [<chemin>|aucune] (7.40 : la place de la copie de travail dans l'arbre du panneau Briques, branches séparées par / ; sans argument : la sienne et les proposées), catalogue-arbre [<chemin>|tout [oui|non]] (7.40 : l'arbre du panneau Briques, branches, briques et séries ; un chemin : déplie ou replie cette branche), tags-proposes (les tags des autres briques), filtre-tags [aucun | tag, tag…] (panneau Briques : celles qui portent tous ces tags ; sans argument : l'état), tags-deplier <proposes|filtre> [oui|non], nouvelle-brique, importer [<fichier.obj> [échelle] [telle|centre|base] | ajouter | nouvelle] (maillage de Briques/import), exporter <brique> <niveau> (niveau de détail en OBJ vers Briques/import), aspects (liste), aspect <brique|etape> <id|nom|aucun>, aspect-nouveau, aspect-choisir <id|nom|aucun>, aspect-nom <texte>, aspect-couleur <#rrggbb>, aspect-brillance <0 à 1>, aspect-supprimer, procedures (liste), procedure <id|nom|aucune>, procedure-valeur <paramètre> <valeur>, procedure-echelle <k>, procedure-defauts, apercu (la pièce de la procédure choisie : triangles, volume, boîte, ou l'erreur), palette [n | plus | tsl t s l | valider | supprimer] (panneau Aspects : pastilles et éditeur de couleur de l'aspect choisi), corbeille <brique|construction> <id>, axes [oui|non | longueur pas taille] (Modeleur), combiner <union|soustraction|intersection|exclusion|repetition> [cube|cylindre|cone|sphere|boite|transition|n], operation <union|soustraction|intersection|exclusion>, echanger, renvoi <a|b|src> <n>, supprimer, dupliquer, racine, nettoyer (étape choisie), partager <colonnes|lignes>, fermer, verse [n|nouveau|supprimer n], menu [verse|mode|aucun], eclairage [doux|standard|brillant], ouvrir [n] (construction n du catalogue dans un verse), construction-nom <nom> (la construction ou l'assemblage en cours de la cellule active), vue3d [lacet tangage distance x y z], trackball [oui|non | tourner dx dy] (cellule active : la caméra libre, sans butée ; tourner : un glisser d'orbite en pixels ; donne les axes de la vue), recadrer, slots-ecran [cellule] (Assembleur : slots visibles et leur position à l'écran, pour viser un glisser), enregistrer-assemblage [nouvelle] [cellule] (sur la construction d'origine, sinon nouvelle), construction-maj [<brique>|tout] (copies des briques posées : celles qui diffèrent du catalogue, ou leur reprise si leurs slots n'ont pas changé), assembleur-choisir <n|seule|aucune> (brique sélectionnée de la cellule active), assembleur-jonction <n|aucune>, assembleur-regler <n> <valeur> (degrés ou unités, au cran), assembleur-retirer (la brique sélectionnée), assembleur-retourner (la brique sélectionnée, sur sa jonction à deux sens), verrou [oui|non] (cellule Assembleur active), graphe [cellule] (classes d'équivalence, liaisons, mobilité), graphe-classe <n|aucune>, graphe-liaison <n|aucune> (liaison de la classe choisie), graphe-regler <n> <valeur> (déplace ce qu'elle entraîne), graphe-entrainer <tr/min> (la liaison choisie tourne en continu ; 0 : arrêt), graphe-bati <n|auto> (la classe qui ne bouge jamais ; auto : la plus grande), graphe-recentrer (la brique du bâti sur l'origine, axes alignés ; toute la construction suit), graphe-exporter [niveau] (la construction en GLB dans Briques/export : un os par classe, le bâti à la racine ; niveau de détail 0 à 3), graphe-fermer <n> <slot> <n> <slot> (cellule verrouillée : amène le slot de la brique n sur celui de l'autre en jouant sur les liaisons, ferme la boucle), catalogue [relire], exemples (installe les exemples : seulement les fichiers absents), meca (liste), meca-choisir <type n|liaison n|aucun>, meca-nouveau <type | liaison [pivot|glissière|pivot glissant|rotule|cardan|encastrement]> (liaison d'après un modèle, avec ses deux types), meca-nom <nom>, meca-supprimer, meca-souder <oui|non>, meca-paire <ajouter n n|retirer i|inverser i>, meca-dupliquer (la liaison choisie, avec de nouveaux types), meca-replier <types|liaisons|emboite|simulation|assemblage> [oui|non] (une section du panneau Méca ; sans oui ni non : bascule), meca-ddl <sim|asm> <ajouter|retirer i|genre i g|axe i x y z|axe i <x|y|z|inverser>|bornes i min max pas|amortissement i v>, meca-ddl asm comme-sim, meca-enregistrer, meca-abandonner, brique <nom|numéro|aucune>, rendu, diagnostic (cellule active), mesure (métrologie : mesures et repères), mesure-outil [oui|non] (cellule Visualisation ou Modeleur active), mesure-viser <x> <y> (un toucher à l'écran), mesure-rayon ox oy oz dx dy dz (un rayon dans le repère de la brique), mesure-effacer, repere <a|b|milieu> (garder une mesure, ou leur milieu, comme repère rN), reperes, repere-oublier, repere-appliquer <rN> <orienter|centrer> [étape] (l'étape choisie de la recette, sinon du modeleur), slot-poser <rN> [inverse] (le slot choisi sur le repère, Z selon son axe ou à l'opposé)";

/// Les modes de travail d'une cellule : nom et icône.
pub const MODES: [(&str, Icon); 14] = [
    ("Visualisation", Icon::Cube),
    ("Modeleur", Icon::Modeleur),
    ("Étapes", Icon::Etapes),
    ("Slots", Icon::Slots),
    ("Liste des slots", Icon::ListeSlots),
    ("Assembleur", Icon::Assembleur),
    ("Graphe", Icon::Graphe),
    ("Recette", Icon::Recette),
    ("Nomenclature", Icon::ListeSlots),
    ("Procédures", Icon::Script),
    ("Aperçu", Icon::Oeil),
    ("Profil", Icon::Profil),
    ("Réseau", Icon::Reseau),
    ("Maillage", Icon::Maillage),
];
/// Les modes, par leur rang dans `MODES`.
const MODE_MODELEUR: u32 = 1;
const MODE_ETAPES: u32 = 2;
/// La brique (à demi transparente) et ses slots en 3D : le cube de chaque slot,
/// faces +X +Y +Z aux couleurs des axes, le slot choisi en vif avec les degrés de
/// liberté de ses liaisons (jaune : simulation, violet : assemblage).
const MODE_SLOTS: u32 = 3;
/// La liste des slots de la copie de travail et les champs du slot choisi.
const MODE_LISTE_SLOTS: u32 = 4;
/// Une ou plusieurs briques ; on assemble en glissant une brique, par un de ses
/// slots, d'une cellule Assembleur à une autre (voir `assembleur`).
const MODE_ASSEMBLEUR: u32 = 5;
/// Le graphe des classes d'équivalence du verse, calculé au verrouillage d'une de
/// ses cellules Assembleur.
const MODE_GRAPHE: u32 = 6;
/// L'arbre CSG lu comme des recettes (src/app/recette.rs).
const MODE_RECETTE: u32 = 7;
/// Les briques du verse par référence, avec leurs quantités.
const MODE_NOMENCLATURE: u32 = 8;
/// Les procédures du disque : la liste, les paramètres d'essai de la choisie, son
/// diagnostic et son script (src/app/procedures.rs).
const MODE_PROCEDURES: u32 = 9;
/// La pièce de la procédure choisie, avec ses paramètres d'essai, en 3D.
const MODE_APERCU: u32 = 10;
/// L'éditeur 2D du profil choisi (src/app/profils.rs).
const MODE_PROFIL: u32 = 11;
/// L'éditeur 3D du réseau choisi : la vue en haut, les réglages en bas
/// (src/app/reseaux.rs).
const MODE_RESEAU: u32 = 12;
/// Examiner et nettoyer le maillage choisi : la vue en haut, le bilan et les
/// nettoyages en bas (src/app/maillages.rs, 5.10).
const MODE_MAILLAGE: u32 = 13;
/// La transparence de la brique entière autour de l'étape choisie, dans le modeleur.
const FANTOME: f32 = 0.22;

/// Le fichier de l'espace de travail (pavage, verses, cellules), à côté de celui des
/// réglages de l'interface.
pub const FICHIER_ESPACE: &str = "espace.txt";

/// Le nom d'un mode dans le fichier de l'espace : en minuscules.
/// La place de la `k`-ième icône discrète du coin haut droit de la cellule `c`
/// (côté `h`, marge `m`) : de droite à gauche, puis, quand la place manque, sur
/// une rangée de plus en dessous.
fn coin(c: Rect, k: usize, h: f32, m: f32) -> Rect {
    let par_rangee = (((c.w - 2.0 * m) / h).floor() as usize).max(1);
    let (rangee, rang) = (k / par_rangee, k % par_rangee);
    Rect::new(c.right() - m - (rang as f32 + 1.0) * h, c.y + m + rangee as f32 * h, h, h)
}

fn cle_mode(m: u32) -> String {
    MODES.get(m as usize).map_or("?".into(), |m| m.0.to_lowercase().replace(' ', "-"))
}

/// Chaque panneau : son côté, l'icône de sa pastille, son titre.
/// Les trois panneaux du catalogue partagent le côté du début : un seul à la fois.
pub const PANNEAUX: [(Panneau, Side, Icon, &str); 6] = [
    (Panneau::Briques, Side::Start, Icon::Brique, "Briques"),
    (Panneau::Meca, Side::Start, Icon::Meca, "Méca"),
    (Panneau::Constructions, Side::Start, Icon::Constructions, "Constructions"),
    (Panneau::Profils, Side::End, Icon::Profil, "Profils, réseaux et maillages"),
    (Panneau::Aspects, Side::End, Icon::Palette, "Aspects"),
    (Panneau::Interface, Side::End, Icon::Sliders, "Interface"),
];

/// Un nom de panneau, de mode ou d'onglet tel que le pilote l'écrit : sans accent ni
/// majuscule.
fn simple(s: &str) -> String {
    s.to_lowercase().replace(['é', 'è', 'ê', 'ë'], "e").replace(['à', 'â'], "a").replace('ç', "c").replace(['î', 'ï'], "i").replace('ô', "o").replace(['ù', 'û'], "u").replace('-', " ")
}

const BARRE: Id = id("barre-application");
const PASTILLES: Id = id("pastilles");
const ESSAI: Id = id("essai-clavier");
const RECADRER: Id = id("recadrer");
const VERROU: Id = id("verrou");
const CHAMPS_CONSTRUCTION: Id = id("champs-construction");
const ECLAIRAGE: Id = id("eclairage");
const TRACKBALL: Id = id("trackball");
const RELIRE: Id = id("relire-catalogue");
const PANNEAU_ASPECTS: Id = id("panneau-aspects");
/// Les faces d'une brique sans aucun aspect.
const GRIS_NEUTRE: Color = [0xB4, 0xB4, 0xB4, 255];
const CHAMPS_ASPECT: Id = id("champs-aspect");
const LIGNES: Id = id("lignes-catalogue");
const ETAPES: Id = id("etapes");
const LIGNES_ETAPES: Id = id("lignes-etapes");
const CHAMPS: Id = id("champs-etape");
const ACTIONS: Id = id("actions-modeleur");
const STRUCT: Id = id("structure-etape");
const NOM_BRIQUE: Id = id("nom-brique");
const GESTES_CATALOGUE: Id = id("gestes-catalogue");
const IMPORT: Id = id("import");
const ASPECT_BRIQUE: Id = id("aspect-brique");
const TAGS_BRIQUE: Id = id("tags-brique");
const TAGS_PROPOSES: Id = id("tags-proposes");
const TAGS_REPLI: Id = id("tags-repli");
const FILTRE_REPLI: Id = id("filtre-tags-repli");
const FILTRE_TAGS: Id = id("filtre-tags");
const FAMILLE_BRIQUE: Id = id("famille-brique");
const FAMILLES_REPLI: Id = id("familles-repli");
const FAMILLES_PROPOSEES: Id = id("familles-proposees");
const BRANCHES: Id = id("branches-catalogue");
const SERIES: Id = id("series-catalogue");
/// La branche des briques sans famille, à la fin de l'arbre (7.40).
const NON_CLASSEES: &str = "Non classées";
const ASPECT_ETAPE: Id = id("aspect-etape");

/// Un geste de la rubrique d'import du panneau Briques.
#[derive(Clone, Debug, PartialEq)]
enum GesteImport {
    /// Analyser ce fichier (le refermer s'il l'est déjà).
    Fichier(String),
    Echelle(f64),
    Origine(crate::import::Origine),
    /// Ajouter le maillage : à la copie de travail, ou dans une brique neuve.
    Ajouter(bool),
}
const DEPLIER_DIAGNOSTIC: Id = id("deplier-diagnostic");
const REPERE: Id = id("repere-orientation");
const CHAMPS_AXES: Id = id("champs-axes");
const LISTE_SLOTS: Id = id("liste-slots");
const NOMENCLATURE: Id = id("nomenclature");
const LIGNES_NOMENCLATURE: Id = id("lignes-nomenclature");
const LIGNES_SLOTS: Id = id("lignes-slots");
const CHAMPS_SLOT: Id = id("champs-slot");
const GESTES_SLOT: Id = id("gestes-slot");
const ACTIONS_SLOTS: Id = id("actions-slots");
const SLOTS_3D: Id = id("slots-3d");
const PILOTE: Id = id("barre-pilote");
const LIGNES_MECA: Id = id("lignes-meca");
const GESTES_MECA: Id = id("gestes-meca");
const CHAMPS_MECA: Id = id("champs-meca");

/// La couleur du cube de démonstration.
const COULEUR_CUBE: Color = [0x4A, 0x45, 0xE0, 255];

/// Une photo lue pour le calque d'un profil : son nom dans `Briques/calques`,
/// sa taille, ses pixels RGBA (de haut en bas) et son numéro de lecture (le rendu
/// recharge sa texture quand il change).
pub struct Photo {
    pub fichier: String,
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub num: u64,
}

/// Une vue 3D : son rectangle à l'écran, sa matrice (projection × caméra) et ce
/// qu'elle montre : les objets de son verse (maillage et place) ; le cube de
/// démonstration si le verse est vide.
#[derive(Clone)]
pub struct Vue3d {
    pub rect: Rect,
    pub mvp: Mat4,
    /// Chaque objet : son maillage, sa place, son opacité.
    pub objets: Vec<(Arc<Maillage>, Mat4, f32)>,
    pub cube: bool,
    pub eclairage: Eclairage,
    /// La place de l'œil, pour les reflets.
    pub oeil: [f32; 3],
}

/// L'éclairage d'une cellule, dans l'ordre des positions de son interrupteur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Eclairage {
    /// Ombrage doux : ciel et sol, sans reflet.
    Doux,
    #[default]
    Standard,
    /// Façon studio : lumière qui suit l'œil, reflets de plastique.
    Brillant,
}

impl Eclairage {
    const TOUS: [Eclairage; 3] = [Eclairage::Doux, Eclairage::Standard, Eclairage::Brillant];

    pub fn nom(self) -> &'static str {
        match self {
            Eclairage::Doux => "doux",
            Eclairage::Standard => "standard",
            Eclairage::Brillant => "brillant",
        }
    }

    fn de(nom: &str) -> Option<Eclairage> {
        Self::TOUS.into_iter().find(|e| e.nom() == nom)
    }

    /// La position de l'interrupteur : 0 à gauche, 2 à droite.
    fn position(self) -> u8 {
        self as u8
    }

    /// La position suivante, de gauche à droite puis retour à gauche.
    fn suivant(self) -> Eclairage {
        Self::TOUS[(self as usize + 1) % 3]
    }
}

/// La place d'une brique posée : la rotation du quaternion (x, y, z, w), puis la
/// translation. Matrice par colonnes.
fn placement(p: [f32; 3], q: [f32; 4]) -> Mat4 {
    let n = (q.iter().map(|x| x * x).sum::<f32>()).sqrt();
    let [x, y, z, w] = if n > 1e-6 { q.map(|c| c / n) } else { [0.0, 0.0, 0.0, 1.0] };
    [
        1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w), 0.0,
        2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w), 0.0,
        2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y), 0.0,
        p[0], p[1], p[2], 1.0,
    ]
}

/// Une ligne de l'arbre des étapes.
struct Rangee {
    i: usize,
    niveau: usize,
    guides: Vec<bool>,
    dernier: bool,
    enfants: bool,
    role: String,
    /// Déjà listée plus haut (renvoyée deux fois) : ses enfants ne sont pas répétés.
    deja: bool,
    /// Hors de l'arbre : la racine ne l'atteint pas.
    hors: bool,
    /// Le plus proche ancêtre qui la déplace, la tourne ou la met à l'échelle.
    transforme_par: Option<String>,
}

/// Le rôle d'une étape dans son parent.
fn role(parent: &str, cle: &str) -> String {
    match (parent, cle) {
        ("subtract", "a") => "base",
        ("subtract", "b") => "retire",
        ("union", _) => "ajoute",
        ("intersect", _) => "garde",
        ("xor", _) => "exclut",
        ("repeat", _) => "motif",
        _ => cle,
    }
    .to_string()
}

fn transformee(e: &Etape) -> bool {
    e.translation != [0.0; 3] || e.rotation != [0.0; 3] || e.echelle != [1.0; 3]
}

/// Les lignes de l'arbre des étapes : depuis la racine, en profondeur, puis celles
/// que la racine n'atteint pas.
fn rangees(a: &Arbre) -> Vec<Rangee> {
    #[allow(clippy::too_many_arguments)]
    fn visite(a: &Arbre, i: usize, niveau: usize, guides: Vec<bool>, dernier: bool, role_: String, par: Option<String>, vu: &mut [bool], out: &mut Vec<Rangee>) {
        let deja = std::mem::replace(&mut vu[i], true);
        let e = &a.etapes[i];
        let enfants: Vec<(usize, &str)> = if deja { Vec::new() } else { e.renvois.iter().filter_map(|(k, r)| Some((a.etapes.iter().position(|x| &x.id == r)?, k.as_str()))).collect() };
        out.push(Rangee { i, niveau, guides: guides.clone(), dernier, enfants: !enfants.is_empty(), role: role_, deja, hors: false, transforme_par: par.clone() });
        let nom = if e.nom.is_empty() { e.id.clone() } else { e.nom.clone() };
        let par = if transformee(e) { Some(nom) } else { par };
        let sous: Vec<bool> = if niveau == 0 { Vec::new() } else { guides.iter().copied().chain([!dernier]).collect() };
        let n = enfants.len();
        for (k, (j, cle)) in enfants.into_iter().enumerate() {
            visite(a, j, niveau + 1, sous.clone(), k + 1 == n, role(&e.genre, cle), par.clone(), vu, out);
        }
    }
    let mut vu = vec![false; a.etapes.len()];
    let mut out = Vec::new();
    if let Some(r) = a.etapes.iter().position(|e| e.id == a.racine) {
        visite(a, r, 0, Vec::new(), true, String::new(), None, &mut vu, &mut out);
    }
    for i in 0..a.etapes.len() {
        if !vu[i] {
            vu[i] = true;
            out.push(Rangee { i, niveau: 0, guides: Vec::new(), dernier: true, enfants: false, role: String::new(), deja: false, hors: true, transforme_par: None });
        }
    }
    out
}

/// Une boîte en clair, sans coupure entre un axe et ses bornes :
/// « x -0,2…2,5 · y … · z … ».
fn texte_boite(lo: [f64; 3], hi: [f64; 3]) -> String {
    (0..3).map(|k| format!("{}\u{a0}{}…{}", ["x", "y", "z"][k], fr(lo[k]), fr(hi[k]))).collect::<Vec<_>>().join(" · ")
}

/// Les ancêtres d'une étape, du parent à la racine, par le premier chemin depuis
/// la racine (celui de la liste des étapes). Vide pour la racine ou une étape hors
/// de l'arbre.
fn ancetres<'a>(a: &'a Arbre, id: &str) -> Vec<&'a Etape> {
    fn chercher<'a>(a: &'a Arbre, i: usize, id: &str, vu: &mut [bool], chemin: &mut Vec<&'a Etape>) -> bool {
        if std::mem::replace(&mut vu[i], true) {
            return false;
        }
        let e = &a.etapes[i];
        if e.id == id {
            return true;
        }
        chemin.push(e);
        for (_, r) in &e.renvois {
            if let Some(j) = a.etapes.iter().position(|x| &x.id == r) {
                if chercher(a, j, id, vu, chemin) {
                    return true;
                }
            }
        }
        chemin.pop();
        false
    }
    let mut chemin = Vec::new();
    let mut vu = vec![false; a.etapes.len()];
    match a.etapes.iter().position(|e| e.id == a.racine) {
        Some(r) if chercher(a, r, id, &mut vu, &mut chemin) => {
            chemin.reverse();
            chemin
        }
        _ => Vec::new(),
    }
}

/// L'empreinte du volume d'une étape (d'empreinte `k`) à sa place dans la brique :
/// `k` lui-même si aucun ancêtre ne la transforme, sinon mêlée à leurs placements.
fn cle_en_place(a: &Arbre, id: &str, k: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let places: Vec<&Etape> = ancetres(a, id).into_iter().filter(|x| transformee(x)).collect();
    if places.is_empty() {
        return k;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    k.hash(&mut h);
    for x in places {
        for v in x.translation.iter().chain(&x.rotation).chain(&x.echelle) {
            v.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

/// L'ordre naturel (7.40), casse ignorée : les nombres comparés par leur valeur
/// (« 1x2 » avant « 1x10 »).
fn ordre_naturel(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    let nombre = |c: &mut std::iter::Peekable<std::str::Chars>| {
        let mut n: u64 = 0;
        while let Some(d) = c.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(d as u64);
            c.next();
        }
        n
    };
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let o = nombre(&mut x).cmp(&nombre(&mut y));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(&q);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Un mot de dimension (7.40) : un chiffre d'abord, puis des chiffres et au moins
/// un « x » (« 1x2 », « 2x », « 3x5 »).
fn est_dimension(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_digit()) && w.contains(['x', '×']) && w.chars().all(|c| c.is_ascii_digit() || c == 'x' || c == '×')
}

/// La série d'un nom de brique (7.40) : le nom sans son premier mot de dimension,
/// « … » à sa place (son titre), et ce mot. Aucune sans mot de dimension, ou si
/// rien ne le précède.
fn serie_du_nom(nom: &str) -> Option<(String, String)> {
    let w: Vec<&str> = nom.split_whitespace().collect();
    let j = w.iter().position(|x| est_dimension(x)).filter(|j| *j > 0)?;
    let mut titre = format!("{} …", w[..j].join(" "));
    if j + 1 < w.len() {
        titre += &format!(" {}", w[j + 1..].join(" "));
    }
    Some((titre, w[j].to_string()))
}

/// Une rangée de l'arbre du panneau Briques (7.40).
enum RangCatalogue {
    /// Une branche : son chemin, sa profondeur, ses briques (sous-branches
    /// comprises), dépliée.
    Branche(String, usize, usize, bool),
    /// Une brique seule (son rang au catalogue), à cette profondeur.
    Seule(usize, usize),
    /// Une série : son titre, ses briques (rang au catalogue, dimension), à cette
    /// profondeur.
    Serie(String, Vec<(usize, String)>, usize),
}

/// L'arbre du panneau Briques (7.40) : les briques `vues` (rangs dans `l`) rangées
/// par famille, branches puis briques, dans l'ordre naturel, « Non classées » à
/// la fin ; dans une branche, les briques d'une même série (deux au moins) sur
/// une rangée. Une branche n'est parcourue que dépliée (`ouverte`).
fn arbre_catalogue(l: &[Brique], vues: &[usize], ouverte: &dyn Fn(&str) -> bool) -> Vec<RangCatalogue> {
    let chemin = |i: usize| if l[i].famille.is_empty() { NON_CLASSEES.to_string() } else { l[i].famille.clone() };
    let mut out = Vec::new();
    fn branche(l: &[Brique], vues: &[(usize, String)], parent: &str, prof: usize, ouverte: &dyn Fn(&str) -> bool, out: &mut Vec<RangCatalogue>) {
        // Les sous-branches directes de `parent`
        let sous = |c: &str| -> Option<String> {
            let reste = if parent.is_empty() { c } else { c.strip_prefix(parent)?.strip_prefix('/')? };
            let tete = reste.split('/').next()?;
            Some(if parent.is_empty() { tete.to_string() } else { format!("{parent}/{tete}") })
        };
        let mut noms: Vec<String> = Vec::new();
        for (_, c) in vues {
            if let Some(s) = sous(c) {
                if !noms.contains(&s) {
                    noms.push(s);
                }
            }
        }
        noms.sort_by(|a, b| (a == NON_CLASSEES).cmp(&(b == NON_CLASSEES)).then_with(|| ordre_naturel(a, b)));
        for s in noms {
            let dedans: Vec<(usize, String)> = vues.iter().filter(|(_, c)| c == &s || c.starts_with(&format!("{s}/"))).cloned().collect();
            let ouvert = ouverte(&s);
            out.push(RangCatalogue::Branche(s.clone(), prof, dedans.len(), ouvert));
            if !ouvert {
                continue;
            }
            branche(l, &dedans, &s, prof + 1, ouverte, out);
            // Les briques de la branche elle-même, par série
            let mut groupes: Vec<(String, Vec<(usize, String)>)> = Vec::new();
            let mut seules: Vec<usize> = Vec::new();
            for (i, _) in dedans.iter().filter(|(_, c)| c == &s) {
                match serie_du_nom(&l[*i].nom) {
                    Some((t, d)) => match groupes.iter_mut().find(|g| g.0.to_lowercase() == t.to_lowercase()) {
                        Some(g) => g.1.push((*i, d)),
                        None => groupes.push((t, vec![(*i, d)])),
                    },
                    None => seules.push(*i),
                }
            }
            let mut rangs: Vec<(String, RangCatalogue)> = Vec::new();
            for (t, mut m) in groupes {
                if m.len() < 2 {
                    seules.push(m[0].0);
                    continue;
                }
                m.sort_by(|a, b| ordre_naturel(&a.1, &b.1).then_with(|| ordre_naturel(&l[a.0].nom, &l[b.0].nom)));
                rangs.push((t.replace(" …", ""), RangCatalogue::Serie(t, m, prof + 1)));
            }
            for i in seules {
                rangs.push((l[i].nom.clone(), RangCatalogue::Seule(i, prof + 1)));
            }
            rangs.sort_by(|a, b| ordre_naturel(&a.0, &b.0));
            out.extend(rangs.into_iter().map(|x| x.1));
        }
    }
    let vues: Vec<(usize, String)> = vues.iter().map(|&i| (i, chemin(i))).collect();
    branche(l, &vues, "", 0, ouverte, &mut out);
    out
}

/// Le champ de la famille d'une brique (7.40), sous ses tags (Étapes, Recette) :
/// un chemin de branches ; les familles des autres briques, repliables, se
/// choisissent d'un toucher. Rend (la saisie qui commence, basculer les familles
/// proposées, la famille choisie).
#[allow(clippy::too_many_arguments)]
fn champ_famille(cx: &mut Cx, b: &mut Body, saisie: &mut Option<Saisie>, clavier: &mut Clavier, f: CelluleId, vi: usize, famille: &str, proposees: &[String], ouvertes: bool) -> (Option<Saisie>, bool, Option<String>) {
    let (dp, pale) = (cx.dp, cx.couleurs().pale);
    let h = (cx.commande() * 0.8).round();
    let xl = b.x + 70.0 * dp;
    let y = b.y;
    let mut nouvelle = None;
    cx.text_at(b.x, y + h / 2.0, "famille", 13.5, pale);
    let r = Rect::new(xl, y, b.x + b.w - xl, h);
    let cle = sub_id(FAMILLE_BRIQUE, f as usize);
    let vide = "non classée ; branches séparées par /";
    match saisie.as_mut().filter(|s| s.cle == cle) {
        Some(s) => clavier::champ_dans(cx, b, r, cle, vide, &mut s.ed, clavier, s.erreur, false),
        None => {
            let mut ed = Edition::new(famille);
            clavier::champ_dans(cx, b, r, cle, vide, &mut ed, clavier, false, false);
            if clavier.cible == Some(cle) && saisie.as_ref().is_none_or(|s| s.cle != cle) {
                nouvelle = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::FamilleBrique, ed, erreur: false });
            }
        }
    }
    b.y = y + h + 4.0 * dp;
    let (mut bascule, mut choisie) = (false, None);
    if !proposees.is_empty() {
        if cx.note_depliable(b, sub_id(FAMILLES_REPLI, f as usize), ouvertes, "familles proposées", &format!(" · {}", proposees.len()), false, &[]) {
            bascule = true;
        }
        if ouvertes {
            if let Some(k) = cx.liens_serres(b, sub_id(FAMILLES_PROPOSEES, f as usize), &proposees.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                choisie = Some(proposees[k].clone());
            }
        }
    }
    (nouvelle, bascule, choisie)
}

/// La brique `br` porte-t-elle tous les tags de `filtre` (casse ignorée) ? (4.70)
fn garde_tags(filtre: &[String], br: &Brique) -> bool {
    filtre.iter().all(|t| br.tags.iter().any(|x| x.to_lowercase() == t.to_lowercase()))
}

/// Les tags des briques `l`, avec le nombre de briques qui portent chacun, les
/// plus portés d'abord, puis dans l'ordre alphabétique ; ceux de `filtre` qu'aucune
/// ne porte plus suivent, à 0 (pour pouvoir les retirer du filtre).
fn compte_tags(l: &[Brique], filtre: &[String]) -> Vec<(String, usize)> {
    let mut n: Vec<(String, usize)> = Vec::new();
    for t in l.iter().flat_map(|b| b.tags.iter()) {
        match n.iter_mut().find(|x| x.0.to_lowercase() == t.to_lowercase()) {
            Some(x) => x.1 += 1,
            None => n.push((t.clone(), 1)),
        }
    }
    n.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    for t in filtre {
        if !n.iter().any(|x| x.0.to_lowercase() == t.to_lowercase()) {
            n.push((t.clone(), 0));
        }
    }
    n
}

/// Le volume d'une étape mis à sa place dans la brique : transformé par chacun de
/// ses ancêtres, du parent à la racine.
fn en_place(a: &Arbre, id: &str, mut v: Volume) -> Option<Volume> {
    for anc in ancetres(a, id) {
        if let Ok(x) = csg::placer(anc, &v) {
            v = x?;
        }
    }
    Some(v)
}

/// Les surfaces ouvertes de l'étape `id` à leur place dans la brique (5.40).
fn surfaces_en_place(a: &Arbre, id: &str, mut s: Vec<csg::Surface>) -> Vec<csg::Surface> {
    for anc in ancetres(a, id) {
        s = csg::placer_surfaces(anc, s);
    }
    s
}

/// Ce que modifie un champ du modeleur, dans l'étape choisie.
#[derive(Clone, Debug, PartialEq)]
enum Champ {
    Nom,
    /// Le nom de la brique elle-même (en tête du mode Étapes).
    NomBrique,
    /// Les tags de la brique, séparés par des virgules (4.60).
    TagsBrique,
    /// La famille de la brique, un chemin de branches (7.40).
    FamilleBrique,
    /// Un réglage des axes du Modeleur (0 : longueur, 1 : pas, 2 : taille).
    Axes(usize),
    Nombre(String),
    /// (0 : déplacer, 1 : tourner, 2 : échelle ; l'axe).
    Vecteur(usize, usize),
    /// La position du slot choisi (l'axe).
    Position(usize),
    /// Une répétition du slot choisi (son rang ; 0 : le nombre, 1 à 3 : le pas).
    Repetition(usize, usize),
    /// L'angle des liens « tourner » des slots.
    Angle,
    /// Le nom du type de slot ou de la liaison choisi dans le panneau Méca.
    NomMeca,
    /// Le nom d'une construction du stockage (l'étape de la saisie : son id).
    NomConstruction,
    /// Le nom de l'assemblage en cours d'un verse.
    NomAssemblage,
    /// Un degré de liberté de la liaison choisie (assemblage ? ; son rang ; 0 à 2 :
    /// l'axe, 3 min, 4 max, 5 pas, 6 amortissement).
    Ddl(bool, usize, usize),
    /// Un réglage de l'aspect choisi du panneau Aspects (0 : nom, 1 : couleur,
    /// 2 : brillance) ; l'étape de la saisie : son id.
    Aspect(usize),
    /// Un paramètre d'essai de la procédure choisie (son rang) ; l'étape de la
    /// saisie : l'id de la procédure.
    Procedure(usize),
    /// Un paramètre de l'étape `procedure` choisie (son rang dans la procédure).
    ValeurProcedure(usize),
    /// Le nom du profil choisi, un axe du point choisi, un axe d'une poignée
    /// (0 | 1) du segment choisi ; l'étape de la saisie : l'id du profil.
    NomProfil,
    PointProfil(usize),
    ControleProfil(usize, usize),
    /// La distance réelle (mm) entre les points A et B du calage du calque.
    Calage,
    /// Une cote (0 à 2) ou le centre (3, 4) de la forme qui remplacera le contour
    /// d'un profil.
    FormeProfil(usize),
    /// La distance, le long du segment, du point à insérer dans un profil (2.50).
    InsertionProfil,
    /// La distance réelle entre les points A et B du calage d'un calque de réseau.
    CalageReseau,
    /// Le nom du réseau choisi, le nom, un axe de la place et le rayon de
    /// cintrage du sommet choisi ; l'étape de la saisie : l'id du réseau.
    NomReseau,
    NomSommet,
    PositionSommet(usize),
    Cintrage,
    /// La place (en %), l'échelle et la rotation (6.60) d'une section du
    /// balayage (6.50).
    SectionPosition(usize),
    SectionEchelle(usize),
    SectionRotation(usize),
    /// Le nom du maillage choisi (5.10), la position de son plan de symétrie
    /// (5.20) ; l'étape de la saisie : son id.
    NomMaille,
    PlanMaille,
}

/// L'éditeur de couleur du panneau Aspects, ouvert sous les pastilles : pour
/// l'aspect `aspect`, sur la pastille `rang` (rien : un ajout), en partant de
/// `depart`.
struct EditionCouleur {
    aspect: String,
    rang: Option<usize>,
    depart: Color,
    tsl: [f32; 3],
}

/// Un geste des pastilles du panneau Aspects.
#[derive(Clone, Copy)]
enum GesteCouleur {
    Pastille(usize),
    Plus,
    Valider,
    Supprimer,
}

/// Un geste de l'édition des slots, appliqué après le dessin.
enum GesteSlot {
    Choisir(Option<String>),
    MenuType,
    Ajouter,
    Dupliquer,
    Supprimer,
    Type(String),
    /// Tourner autour d'un axe de la brique, de tant de degrés.
    Tourner(usize, f64),
    Droit,
    AjouterRepetition,
    RetirerRepetition(usize),
    /// Poser le slot sur le repère de rang k de la métrologie (3.10), son axe Z
    /// selon celui du repère, ou à l'opposé.
    PoserRepere(usize, bool),
}

/// Le menu ouvert de la rubrique Structure de l'étape choisie.
#[derive(Clone, PartialEq)]
enum Menu {
    /// Choisir l'opération qui enveloppe l'étape.
    Combiner,
    /// L'opération est choisie (son genre) : choisir l'autre opérande.
    Operande(String),
    /// L'autre opérande sera une étape existante.
    Existante(String),
    /// Changer ce renvoi (a, b, src).
    Renvoi(String),
    /// Confirmer la suppression.
    Supprimer,
}

/// Un geste de la rubrique Structure, appliqué après le dessin.
enum Geste {
    Menu(Option<Menu>),
    Combiner(String, Autre),
    Repeter,
    Operation(String),
    Echanger,
    Renvoi(String, String),
    Supprimer,
    Dupliquer,
    Racine,
    Nettoyer,
}

/// Le champ du modeleur qui a le focus, et le texte en cours de saisie.
struct Saisie {
    cle: Id,
    verse: usize,
    etape: String,
    champ: Champ,
    ed: Edition,
    erreur: bool,
}

/// Les paramètres d'une primitive ou d'une répétition, avec leur valeur par
/// défaut dans rBang.
fn parametres(genre: &str) -> &'static [(&'static str, f64)] {
    match genre {
        "cube" => &[("x", 1.0), ("y", 1.0), ("z", 1.0)],
        "sphere" => &[("r", 0.5), ("segs", 24.0)],
        "cylinder" => &[("r", 0.5), ("h", 1.0), ("segs", 24.0), ("chanfrein_bas", 0.0), ("chanfrein_haut", 0.0), ("segs_chanfrein", 1.0)],
        "cone" => &[("r", 0.5), ("h", 1.0), ("segs", 24.0)],
        "roundedBox" => &[("x", 2.0), ("y", 2.0), ("z", 2.0), ("r", 0.2), ("segs", 8.0)],
        "transition" => &[("rx", 0.5), ("rz", 0.5), ("x", 1.0), ("z", 1.0), ("h_cylindre", 0.5), ("h_transition", 1.0), ("h_prisme", 0.5), ("segs", 24.0), ("segs_transition", 8.0)],
        "repeat" => &[("n", 2.0), ("dx", 0.0), ("dy", 0.0), ("dz", 0.0), ("rx", 0.0), ("ry", 0.0), ("rz", 0.0)],
        // Le chanfrein des arêtes creuses nées de l'union
        "union" => &[("chanfrein", 0.0), ("segs_chanfrein", 1.0)],
        _ => &[],
    }
}

/// Les lignes de champs d'une étape : (libellé, champs).
fn lignes_champs(e: &Etape) -> Vec<(String, Vec<Champ>)> {
    let p = parametres(&e.genre);
    let mut l = vec![("nom".to_string(), vec![Champ::Nom])];
    // Les chanfreins du bas et du haut d'un cylindre sur une même ligne, et le
    // pas de rotation d'une répétition
    let rep = e.genre == "repeat";
    l.extend(p.iter().filter(|(k, _)| *k != "chanfrein_haut" && !(rep && (*k == "ry" || *k == "rz"))).map(|(k, _)| match *k {
        "chanfrein_bas" => ("chanfrein".to_string(), vec![Champ::Nombre(k.to_string()), Champ::Nombre("chanfrein_haut".into())]),
        "rx" if rep => ("tour".to_string(), ["rx", "ry", "rz"].iter().map(|k| Champ::Nombre(k.to_string())).collect()),
        "segs_chanfrein" => ("segs ch.".to_string(), vec![Champ::Nombre(k.to_string())]),
        _ => (k.to_string(), vec![Champ::Nombre(k.to_string())]),
    }));
    l.extend(e.nombres.iter().filter(|(k, _)| !p.iter().any(|x| x.0 == k)).map(|(k, _)| (k.clone(), vec![Champ::Nombre(k.clone())])));
    for (t, nom) in ["déplacer", "tourner", "échelle"].iter().enumerate() {
        l.push((nom.to_string(), (0..3).map(|i| Champ::Vecteur(t, i)).collect()));
    }
    l
}

/// La valeur d'un champ, telle que le champ l'affiche.
fn valeur_champ(e: &Etape, c: &Champ) -> String {
    match c {
        Champ::Nom => e.nom.clone(),
        Champ::NomBrique | Champ::TagsBrique | Champ::FamilleBrique | Champ::Axes(_) | Champ::Position(_) | Champ::Repetition(..) | Champ::Angle | Champ::NomMeca | Champ::NomConstruction | Champ::NomAssemblage | Champ::Ddl(..) | Champ::Aspect(_) | Champ::Procedure(_) | Champ::ValeurProcedure(_) | Champ::NomProfil | Champ::PointProfil(_) | Champ::ControleProfil(..) | Champ::Calage | Champ::FormeProfil(_) | Champ::InsertionProfil | Champ::NomReseau | Champ::NomSommet | Champ::PositionSommet(_) | Champ::Cintrage | Champ::SectionPosition(_) | Champ::SectionEchelle(_) | Champ::SectionRotation(_) | Champ::CalageReseau | Champ::NomMaille | Champ::PlanMaille => String::new(),
        Champ::Nombre(k) => {
            let defaut = parametres(&e.genre).iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
            fin(e.nombres.iter().find(|x| &x.0 == k).map_or(defaut, |x| x.1))
        }
        Champ::Vecteur(t, i) => fin([e.translation, e.rotation, e.echelle][*t][*i]),
    }
}

/// Applique le texte d'un champ à l'étape ; refuse ce qui n'est pas un nombre.
fn appliquer_champ(e: &mut Etape, c: &Champ, texte: &str) -> Result<(), String> {
    if *c == Champ::Nom {
        e.nom = texte.trim().to_string();
        return Ok(());
    }
    let mut x: f64 = texte.trim().replace(',', ".").parse().map_err(|_| format!("« {} » n'est pas un nombre", texte.trim()))?;
    if !x.is_finite() {
        return Err("nombre invalide".into());
    }
    match c {
        Champ::Nombre(k) => {
            if k.starts_with("chanfrein") && x < 0.0 {
                return Err("un chanfrein ne peut pas être négatif".into());
            }
            if k == "n" || k == "segs" || k == "segs_chanfrein" {
                x = x.round();
                if x < 1.0 {
                    return Err(format!("{k} doit valoir au moins 1"));
                }
            }
            match e.nombres.iter_mut().find(|p| &p.0 == k) {
                Some(p) => p.1 = x,
                None => e.nombres.push((k.clone(), x)),
            }
        }
        Champ::Vecteur(t, i) => {
            let v = match t {
                0 => &mut e.translation,
                1 => &mut e.rotation,
                _ => &mut e.echelle,
            };
            v[*i] = x;
        }
        Champ::Nom | Champ::NomBrique | Champ::TagsBrique | Champ::FamilleBrique | Champ::Axes(_) | Champ::Position(_) | Champ::Repetition(..) | Champ::Angle | Champ::NomMeca | Champ::NomConstruction | Champ::NomAssemblage | Champ::Ddl(..) | Champ::Aspect(_) | Champ::Procedure(_) | Champ::ValeurProcedure(_) | Champ::NomProfil | Champ::PointProfil(_) | Champ::ControleProfil(..) | Champ::Calage | Champ::FormeProfil(_) | Champ::InsertionProfil | Champ::NomReseau | Champ::NomSommet | Champ::PositionSommet(_) | Champ::Cintrage | Champ::SectionPosition(_) | Champ::SectionEchelle(_) | Champ::SectionRotation(_) | Champ::CalageReseau | Champ::NomMaille | Champ::PlanMaille => {}
    }
    Ok(())
}

/// Les réglages des axes du Modeleur par défaut : longueur, pas, taille.
const GIZMO: [f64; 3] = [3.0, 0.5, 0.08];

/// Refuse des réglages d'axes absurdes ou trop lourds à dessiner.
fn gizmo_valide(g: [f64; 3]) -> Result<(), String> {
    let [l, p, t] = g;
    if !(0.1..=100.0).contains(&l) {
        return Err("longueur des axes : de 0,1 à 100".into());
    }
    if !(0.01..=100.0).contains(&p) || l / p > 400.0 {
        return Err("pas des graduations : au moins 0,01, et pas plus de 400 graduations par axe".into());
    }
    if !(0.0..=1.0).contains(&t) {
        return Err("taille des graduations : de 0 à 1 (rapport au pas)".into());
    }
    Ok(())
}

/// La vue d'une caméra dans un rectangle : la matrice de vue, la matrice
/// complète (projection × vue), et la place de l'œil.
fn vue(c: &Camera, r: Rect) -> (Mat4, Mat4, [f32; 3]) {
    let (_, haut, ar) = c.axes();
    let eye: [f32; 3] = std::array::from_fn(|i| c.target[i] + c.dist * ar[i]);
    let view = math::look_at(eye, c.target, haut);
    // Le rapport suit la cellule : c'est lui qui adapte la 3D à la place
    let proj = math::perspective(FOV.to_radians(), r.w / r.h, 0.02, 200.0);
    (view, math::mul(&proj, &view), eye)
}

/// Les couleurs des axes X, Y, Z (celles de rBang).
const COULEURS_AXES: [Color; 3] = [[0xDD, 0x33, 0x33, 255], [0x33, 0xBB, 0x44, 255], [0x33, 0x77, 0xDD, 255]];

/// Une clé de rendu du modeleur en (copie, révision, suite : « /étape » ou vide).
fn cle_edition(k: &str) -> Option<(u64, u32, &str)> {
    let (uid, reste) = k.strip_prefix("ed")?.split_once('.')?;
    let (rev, suite) = reste.find('/').map_or((reste, ""), |i| reste.split_at(i));
    Some((uid.parse().ok()?, rev.parse().ok()?, suite))
}

/// Un nombre en base 36, pour les ids.
fn base36(mut x: u64) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(x % 36) as usize]);
        x /= 36;
        if x == 0 {
            break;
        }
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn maintenant_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64)
}

/// Un nombre à la française, sans zéros inutiles.
/// « 1 brique », « 3 briques » ; `posees` : « 1 brique posée ».
fn briques(n: usize, posees: bool) -> String {
    match (n, posees) {
        (1, false) => "1 brique".into(),
        (1, true) => "1 brique posée".into(),
        (n, false) => format!("{n} briques"),
        (n, true) => format!("{n} briques posées"),
    }
}

fn fr(x: f64) -> String {
    court(x).replace('.', ",")
}

/// Un nombre à la française, à 6 décimales au plus (sans zéros inutiles) : pour
/// les champs de saisie et les transformations, où 3 décimales cachent un écart.
fn fin(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.replace('.', ",") }
}

/// Les transformations propres d'une étape, en clair (vide si aucune).
fn transformations(e: &Etape) -> String {
    let t = |v: [f64; 3]| v.iter().map(|x| fin(*x)).collect::<Vec<_>>().join(" ");
    let mut l = Vec::new();
    if e.translation != [0.0; 3] {
        l.push(format!("déplacée {}", t(e.translation)));
    }
    if e.rotation != [0.0; 3] {
        l.push(format!("tournée {} (degrés)", t(e.rotation)));
    }
    if e.echelle != [1.0; 3] {
        l.push(format!("échelle {}", t(e.echelle)));
    }
    l.join(" · ")
}

/// Le résumé d'une étape à droite de sa ligne : les dimensions d'une primitive, le
/// nombre et le pas d'une répétition, le genre d'une opération.
fn resume_etape(a: &Arbre, e: &Etape) -> String {
    let n = |k: &str, d: f64| fr(e.nombres.iter().find(|x| x.0 == k).map_or(d, |x| x.1));
    match e.genre.as_str() {
        "maillage" => match a.maillage(&e.maillage) {
            Some(m) => format!("{} · {} triangles", if m.source.is_empty() { "maillage" } else { &m.source }, m.triangles.len()),
            None => format!("maillage {} absent", e.maillage),
        },
        "procedure" => match a.procedure(&e.procedure) {
            Some(p) => {
                let v = valeurs_procedure(a, e);
                if v.is_empty() { p.nom.clone() } else { format!("{} · {v}", p.nom) }
            }
            None => format!("procédure {} absente", e.procedure),
        },
        "cube" => format!("{} × {} × {}", n("x", 1.0), n("y", 1.0), n("z", 1.0)),
        "roundedBox" => format!("{} × {} × {} · arrondi {}", n("x", 2.0), n("y", 2.0), n("z", 2.0), n("r", 0.2)),
        "transition" => format!(
            "ellipse {} × {} → {} × {} · h {} + {} + {}",
            n("rx", 0.5),
            n("rz", 0.5),
            n("x", 1.0),
            n("z", 1.0),
            n("h_cylindre", 0.5),
            n("h_transition", 1.0),
            n("h_prisme", 0.5)
        ),
        "sphere" => format!("r {}", n("r", 0.5)),
        "cylinder" if n("chanfrein_bas", 0.0) != "0" || n("chanfrein_haut", 0.0) != "0" => {
            format!("r {} · h {} · chanfrein {} / {}", n("r", 0.5), n("h", 1.0), n("chanfrein_bas", 0.0), n("chanfrein_haut", 0.0))
        }
        "cylinder" | "cone" => format!("r {} · h {}", n("r", 0.5), n("h", 1.0)),
        "union" if n("chanfrein", 0.0) != "0" => format!("Union · chanfrein {}", n("chanfrein", 0.0)),
        "repeat" => {
            let non_nul = |k: &&&str| e.nombres.iter().any(|x| x.0 == **k && x.1 != 0.0);
            let pas: Vec<String> = ["dx", "dy", "dz"].iter().filter(non_nul).map(|k| format!("{} {}", &k[1..], n(k, 0.0))).collect();
            let tour: Vec<String> = ["rx", "ry", "rz"].iter().filter(non_nul).map(|k| format!("{} {}°", &k[1..], n(k, 0.0))).collect();
            let mut s = format!("× {}", n("n", 2.0));
            if !pas.is_empty() { s += &format!(" · pas {}", pas.join(" ")); }
            if !tour.is_empty() { s += &format!(" · tour {}", tour.join(" ")); }
            s
        }
        g => genre_fr(g).to_string(),
    }
}

/// Les valeurs d'une étape `procedure`, sans les paramètres que leur condition
/// écarte : « taille M6 · longueur 20 ».
fn valeurs_procedure(a: &Arbre, e: &Etape) -> String {
    let Some(p) = a.procedure(&e.procedure) else { return format!("procédure {} absente", e.procedure) };
    e.valeurs
        .iter()
        .filter(|(k, _)| p.parametres.iter().find(|x| &x.nom == k).is_none_or(|x| crate::procedure::actif(x, &e.valeurs)))
        .map(|(k, v)| format!("{k} {}", v.replace('.', ",")))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Le genre d'une étape, en français.
fn genre_fr(g: &str) -> &str {
    match g {
        "cube" => "cube",
        "sphere" => "sphère",
        "cylinder" => "cylindre",
        "cone" => "cône",
        "roundedBox" => "boîte arrondie",
        "transition" => "transition",
        "union" => "union",
        "subtract" => "soustraction",
        "intersect" => "intersection",
        "xor" => "exclusion",
        "repeat" => "répétition",
        "maillage" => "maillage",
        "procedure" => "procédure",
        _ => g,
    }
}

/// Un nombre sans zéros inutiles.
fn court(x: f64) -> String {
    let s = format!("{x:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Le nom d'une étape pour l'interface : son nom, sinon son id.
fn nom_etape(a: &Arbre, id: &str) -> String {
    a.etapes.iter().find(|e| e.id == id).map_or(format!("{id} (absente)"), |e| if e.nom.is_empty() { e.id.clone() } else { e.nom.clone() })
}

/// La boîte qui englobe des objets placés : les coins de la boîte de chaque maillage,
/// mis à leur place.
fn boite(objets: &[(Arc<Maillage>, Mat4, f32)]) -> Option<([f32; 3], [f32; 3])> {
    let mut b: Option<([f32; 3], [f32; 3])> = None;
    for (m, t, _) in objets {
        for k in 0..8 {
            let c = [if k & 1 == 0 { m.min[0] } else { m.max[0] }, if k & 2 == 0 { m.min[1] } else { m.max[1] }, if k & 4 == 0 { m.min[2] } else { m.max[2] }];
            let p: [f32; 3] = std::array::from_fn(|i| t[i] * c[0] + t[4 + i] * c[1] + t[8 + i] * c[2] + t[12 + i]);
            let (lo, hi) = b.get_or_insert((p, p));
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    b
}

/// Un verse : un monde 3D montré par une ou plusieurs cellules. Il montre une brique
/// seule (choisie dans le catalogue), ou une construction du stockage : un verse
/// construction ne change pas quand on choisit une brique.
#[derive(Clone, Debug)]
pub struct Verse {
    pub nom: String,
    /// Ce que montre le verse, toujours une liste d'instances (vide : rien ; une
    /// seule : une brique à l'origine), avec la copie de chaque brique posée, ses
    /// types de slots et ses liaisons. Son id dit d'où il vient : vide, un
    /// assemblage libre, qui suit le catalogue et s'écrit dans espace.txt ; sinon
    /// une construction enregistrée (copies figées), ou, `brouillon`, sa
    /// modification en cours (Briques/brouillons).
    pub assemblage: Arc<Construction>,
    /// L'id de construction (ou de brouillon) lu dans espace.txt, tant que le
    /// stockage ne l'a pas donnée.
    a_charger: Option<String>,
    /// La copie de travail du modeleur, quand une cellule de ce verse est en mode
    /// Modeleur ou Étapes : toutes ses cellules la montrent.
    pub edition: Option<Copie>,
    /// La construction est un assemblage en cours (mode Assembleur), gardé dans
    /// Briques/brouillons tant qu'il n'est pas enregistré comme construction.
    pub brouillon: bool,
    /// L'id de la construction enregistrée dont le brouillon est parti, que
    /// « Enregistrer » réécrit.
    pub origine: Option<String>,
    /// Le graphe des classes d'équivalence, calculé tant qu'une cellule Assembleur
    /// verrouillée montre ce verse.
    pub graphe: Option<Arc<Graphe>>,
}

/// La copie de travail d'une brique dans le modeleur. Elle ne touche jamais le
/// catalogue.
#[derive(Clone, Debug)]
pub struct Copie {
    /// Unique dans le lancement, pour les clés de rendu.
    pub uid: u64,
    /// Augmente à chaque modification ; 0 : identique à la brique d'origine.
    pub revision: u32,
    pub brique: Brique,
    /// L'étape choisie, que la cellule Étapes désigne et que la cellule Modeleur
    /// montre.
    pub choisie: Option<String>,
    /// Le slot choisi (son id), désigné par la Liste des slots ou en le touchant
    /// dans le mode Slots.
    pub slot: Option<String>,
    /// (révision, différente de la brique enregistrée) : la dernière comparaison.
    pub ecart: std::cell::Cell<Option<(u32, bool)>>,
}

impl Copie {
    /// La clé de rendu de la brique entière.
    fn cle(&self) -> String {
        format!("ed{}.{}", self.uid, self.revision)
    }

    /// La clé de rendu du volume d'une étape (l'arbre évalué à partir d'elle).
    fn cle_etape(&self, e: &str) -> String {
        format!("{}/{e}", self.cle())
    }

    fn racine(&self) -> Option<&str> {
        self.brique.csg.as_ref().map(|a| a.racine.as_str())
    }
}

impl Verse {
    fn vide(nom: String) -> Verse {
        Verse { nom, assemblage: Arc::new(Construction::default()), a_charger: None, edition: None, brouillon: false, origine: None, graphe: None }
    }

    /// Un assemblage libre : ni construction enregistrée, ni son brouillon.
    fn libre(&self) -> bool {
        self.assemblage.id.is_empty() && self.a_charger.is_none()
    }

    /// Rien n'est posé (ni à charger).
    fn est_vide(&self) -> bool {
        self.assemblage.instances.is_empty() && self.a_charger.is_none()
    }

    /// Les briques posées.
    fn instances(&self) -> &[Instance] {
        &self.assemblage.instances
    }

    /// La brique du verse, quand il n'en a qu'une.
    fn brique(&self) -> Option<&String> {
        match &self.assemblage.instances[..] {
            [i] if self.a_charger.is_none() => Some(&i.brique),
            _ => None,
        }
    }

    /// Ce que montre le verse, pour savoir si une cellule s'est déjà cadrée dessus :
    /// la construction, la brique seule d'un assemblage libre, ou l'assemblage ;
    /// rien tant que sa construction n'est pas là.
    fn contenu(&self) -> Option<String> {
        if self.a_charger.is_some() || self.assemblage.instances.is_empty() {
            return None;
        }
        if !self.libre() {
            return Some(format!("construction {}", self.assemblage.id));
        }
        Some(self.brique().cloned().unwrap_or_else(|| "assemblage".into()))
    }
}

/// Un entier en groupes de trois chiffres (espace insécable) : 13 312.
fn milliers(n: usize) -> String {
    let t = n.to_string();
    let mut r = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            r.push('\u{a0}');
        }
        r.push(c);
    }
    r
}

/// La clé d'un rendu : l'id de la brique et sa date de modification, pour qu'une
/// construction dessine sa propre copie même si le catalogue a changé depuis.
fn cle(b: &Brique) -> String {
    format!("{}@{}", b.id, b.modifiee)
}

/// Ce qui appartient à une cellule (son mode est dans la surface) : son verse, sa
/// caméra, et la brique sur laquelle elle s'est cadrée.
#[derive(Clone)]
struct Cellule {
    verse: usize,
    cam: Camera,
    cadree: Option<String>,
    /// L'éclairage, choisi par l'interrupteur de la cellule.
    eclairage: Eclairage,
    /// En mode Modeleur : les axes tracés à l'origine CSG (le repère
    /// d'orientation du coin les montre ou les cache).
    axes: bool,
    /// En mode Assembleur : la cellule verrouillée (le cadenas de sa barre).
    verrou: bool,
    /// En mode Réseau : la vue d'axe (aucune : la 3D).
    vue_axe: Option<reseaux::VueAxe>,
    /// En mode Réseau : la construction du verse en calque (6.40).
    fond: Option<reseaux::Fond>,
}

/// Le rendu d'une brique, calculé à part : son maillage, ou pourquoi il manque.
#[derive(Clone, Debug, Default)]
pub struct Rendu {
    pub maillage: Option<Arc<Maillage>>,
    pub remarques: Vec<String>,
    /// Le diagnostic du volume, et, s'il relève une anomalie, les étapes
    /// intermédiaires qui en ont : (nom, genre, diagnostic).
    pub diagnostic: Option<Diagnostic>,
    pub etapes_en_defaut: Vec<(String, String, Diagnostic)>,
    /// Pour une copie de travail du modeleur : ce que l'on sait de chaque étape
    /// calculée.
    pub par_etape: Vec<InfoEtape>,
    /// La durée du calcul, en secondes.
    pub duree: f32,
    /// Montré dès le maillage prêt : les diagnostics se font encore, ils
    /// arriveront dans un rendu complet.
    pub diagnostics_en_cours: bool,
    /// Relu du cache des rendus (`rendus/<id>/lod0.obj`), sans calcul.
    pub depuis_cache: bool,
    /// Les étapes qui portent des surfaces ouvertes : leurs triangles, par id
    /// (5.40.1).
    pub ouvertes: HashMap<String, usize>,
}

/// Le calcul de fond d'un niveau de détail.
struct TacheLod {
    quoi: String,
    fini: Arc<std::sync::atomic::AtomicBool>,
    suivi: Arc<csg::Suivi>,
    /// (clé, niveau), à revoir s'il est arrêté.
    cle: (String, usize),
}

/// Où un calcul trouve, et met, le niveau 0 d'une brique en cache.
struct Cache {
    chemin: PathBuf,
    empreinte: String,
    /// Seulement pour une brique du catalogue : celle qu'embarque une construction
    /// peut différer sous le même id.
    ecrire: bool,
    /// Le rendu relu suffit (s'il est sans anomalie) : pas une copie de travail.
    suffit: bool,
}

impl Rendu {
    /// En une ligne, pour le panneau et le pilote.
    pub fn resume(&self) -> String {
        let suite = if self.diagnostics_en_cours {
            " ; diagnostics en cours"
        } else if self.depuis_cache {
            " ; relus du cache"
        } else {
            ""
        };
        match &self.maillage {
            Some(m) => format!("{} triangles, calculés en {:.1} s{suite}", m.triangles, self.duree),
            None => format!("rien à dessiner (calcul de {:.1} s){suite}", self.duree),
        }
    }
}

/// Ce que le modeleur sait d'une étape calculée.
#[derive(Clone, Debug)]
pub struct InfoEtape {
    pub id: String,
    pub diagnostic: Diagnostic,
    /// L'étendue de son volume (min, max), dans le repère où son parent la reçoit.
    pub boite: Option<([f64; 3], [f64; 3])>,
    /// L'étendue de son volume à sa place dans la brique, quand un ancêtre la
    /// transforme.
    pub boite_brique: Option<([f64; 3], [f64; 3])>,
    /// Pour une union, une soustraction ou une intersection : les plans où les
    /// faces de ses deux opérandes coïncident.
    pub communes: Vec<diagnostic::Commune>,
    /// a et b occupent le même volume (même boîte, même volume) : toutes leurs
    /// faces sont confondues.
    pub identiques: bool,
}

impl InfoEtape {
    /// Les faces confondues entre a et b, en clair : résumé quand a et b sont le
    /// même solide, ou quand les plans sont nombreux. `None` s'il n'y en a pas.
    fn texte_communes(&self) -> Option<String> {
        if self.identiques {
            return Some("a et b occupent le même volume : toutes leurs faces sont confondues".into());
        }
        let l: Vec<String> = self.communes.iter().map(|c| c.texte().replace('.', ",")).collect();
        match l.len() {
            0 => None,
            n if n > 4 => Some(format!("faces confondues entre a et b sur {n} plans, dont {}…", l[..3].join(", "))),
            _ => Some(format!("faces confondues entre a et b : {}", l.join(", "))),
        }
    }
}

/// Évalue l'arbre CSG d'une brique, dans un fil à part ; `toutes` : diagnostiquer
/// aussi chaque étape (pour le modeleur) ; `etape` : rendre seulement cette étape,
/// à sa place dans la brique (recentrée comme la brique entière).
/// Le rendu de la brique entière est publié deux fois : dès le maillage prêt
/// (`diagnostics_en_cours`), puis complet ; `annule` arrête les diagnostics devenus
/// inutiles, sans rien publier. Avec `memoire` (une copie de travail), les volumes
/// et les diagnostics des étapes inchangées sont repris.
#[allow(clippy::too_many_arguments)]
fn calculer(arbre: Arbre, palette: csg::Palette, toutes: bool, etape: Option<String>, suivi: Arc<csg::Suivi>, annule: Arc<std::sync::atomic::AtomicBool>, cache: Option<Cache>, memoire: Option<Arc<Mutex<csg::Memoire>>>) -> Arc<Mutex<Option<Rendu>>> {
    let res = Arc::new(Mutex::new(None));
    let r = res.clone();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let arrete = || annule.load(std::sync::atomic::Ordering::Relaxed);
        // Le niveau 0 en cache, à jour : montré tout de suite. Il suffit pour une
        // brique enregistrée sans anomalie ; sinon (une copie de travail veut le
        // détail des étapes, une anomalie ses étapes en défaut) le calcul suit.
        let mut montre = false;
        if let Some((c, lu)) = cache.as_ref().and_then(|c| Some((c, crate::lod::lire(&c.chemin, &c.empreinte)?))) {
            let complet = c.suffit && (lu.ouverte || lu.diagnostic.as_ref().is_some_and(|d| d.anomalies() == 0));
            let noms = crate::modele::aspects_de(&arbre);
            let aspects: Vec<u16> = lu.aspects.iter().map(|a| noms.iter().position(|x| x == a).map_or(0, |k| k as u16 + 1)).collect();
            let maillage = Some(Arc::new(csg::maillage_de(&lu.sommets, &lu.triangles, &aspects, &palette, None))).filter(|m| m.triangles > 0);
            if let Ok(mut x) = r.lock() {
                *x = Some(Rendu { maillage, remarques: lu.remarques, diagnostic: lu.diagnostic, duree: t0.elapsed().as_secs_f32(), depuis_cache: true, diagnostics_en_cours: !complet, ..Default::default() });
            }
            if complet {
                return;
            }
            montre = true;
        }
        let suivi = Some(&*suivi);
        let phase = |nom: &str, total: usize| {
            csg::avancer(suivi, |a| *a = csg::Avancement { phase: nom.into(), total, arret: a.arret, ..Default::default() });
        };
        let mem = memoire.as_deref();
        // Évalue l'arbre depuis `racine`, avec la mémoire s'il y en a une
        let evaluer = |racine: &str| {
            let a = if racine == arbre.racine { std::borrow::Cow::Borrowed(&arbre) } else { std::borrow::Cow::Owned(Arbre { racine: racine.to_string(), ..arbre.clone() }) };
            match mem {
                Some(m) => csg::evaluer_memoire(&a, suivi, m),
                None => csg::evaluer_suivi(&a, suivi),
            }
        };
        // Le diagnostic d'un volume d'empreinte `k` (de l'étape `id`) : repris, ou
        // fait et rangé
        let diagnostiquer = |k: Option<u64>, id: &str, v: &Volume| -> Diagnostic {
            let garde = mem.zip(k);
            if let Some(d) = garde.and_then(|(m, k)| {
                let mut m = m.lock().ok()?;
                let t = m.tour;
                m.diagnostics.prendre(k, t)
            }) {
                return d;
            }
            let d = diagnostic::diagnostiquer(v);
            if let Some((m, k)) = garde {
                if let Ok(mut m) = m.lock() {
                    let t = m.tour;
                    m.diagnostics.ranger(k, id, d.clone(), t);
                }
            }
            d
        };
        let rendu = std::panic::catch_unwind(|| {
            if let Some(id) = &etape {
                // Le volume de la racine (pour le centre) et celui de l'étape,
                // repris de la mémoire, sans réévaluer la brique ; sinon évalués
                let cles = csg::empreintes(&arbre, csg::Finesse::niveau(0));
                let cle = |x: &str| arbre.etapes.iter().position(|y| y.id == x).and_then(|i| cles.get(i).copied());
                // Le volume et les surfaces ouvertes (5.40), repris ensemble
                let repris = |x: &str| -> Option<(Option<Volume>, csg::Surfaces)> {
                    let k = cle(x)?;
                    let mut m = mem?.lock().ok()?;
                    Some((m.volume(k)?, m.surfaces(k)?))
                };
                let mut remarques = Vec::new();
                let racine = repris(&arbre.racine).unwrap_or_else(|| {
                    let e = evaluer(&arbre.racine);
                    remarques = e.remarques;
                    (e.volume, e.surfaces)
                });
                let (propre, propres) = repris(id).unwrap_or_else(|| {
                    let e = evaluer(id);
                    remarques.extend(e.remarques);
                    (e.volume, e.surfaces)
                });
                // Arrêtée en route : le volume est incomplet
                if arrete() {
                    return None;
                }
                phase("maillage", 0);
                let centre = csg::boite_rendu(racine.0.as_ref(), &racine.1).map(|(lo, hi)| std::array::from_fn(|i| ((lo[i] + hi[i]) / 2.0) as f32));
                // À sa place dans la brique (une chose libre n'a pas d'ancêtre)
                let vol = propre.and_then(|v| en_place(&arbre, id, v));
                let surf = surfaces_en_place(&arbre, id, Vec::clone(&propres));
                let maillage = Some(Arc::new(csg::maillage_rendu(vol.as_ref(), &surf, &palette, centre))).filter(|m| m.triangles > 0);
                let diag = vol.as_ref().map(|v| diagnostiquer(cle(id).map(|k| cle_en_place(&arbre, id, k)), &format!("{id}@place"), v));
                return Some(Rendu { maillage, remarques, diagnostic: diag, ..Default::default() });
            }
            let e = evaluer(&arbre.racine);
            // Arrêtée en route : le volume est incomplet
            if arrete() {
                return None;
            }
            phase("maillage", 0);
            let maillage = Some(Arc::new(csg::maillage_rendu(e.volume.as_ref(), &e.surfaces, &palette, None))).filter(|m| m.triangles > 0);
            // Montrer tout de suite (si le cache ne l'a pas déjà fait) ; les
            // diagnostics suivent
            if !montre {
                if let Ok(mut x) = r.lock() {
                    *x = Some(Rendu { maillage: maillage.clone(), remarques: e.remarques.clone(), duree: t0.elapsed().as_secs_f32(), diagnostics_en_cours: true, ..Default::default() });
                }
            }
            if arrete() {
                return None;
            }
            phase("diagnostic", 0);
            let diag = e.volume.as_ref().map(|v| diagnostiquer(e.empreintes.get(&arbre.racine).copied(), &arbre.racine, v));
            // Une anomalie : chercher les étapes où elle apparaît
            let mut etapes_en_defaut = Vec::new();
            let mut par_etape = Vec::new();
            if toutes || diag.as_ref().is_some_and(|d| d.anomalies() > 0) {
                phase("diagnostic des étapes", e.etapes.len());
                let volume = |id: &str| e.etapes.iter().find(|x| x.0 == id).map(|x| &x.3);
                for (id, nom, genre, v) in &e.etapes {
                    if arrete() {
                        return None;
                    }
                    csg::avancer(suivi, |a| {
                        a.faites += 1;
                        a.etape = nom.clone();
                    });
                    let k = e.empreintes.get(id).copied();
                    let d = diagnostiquer(k, id, v);
                    if d.anomalies() > 0 {
                        etapes_en_defaut.push((nom.clone(), genre.clone(), d.clone()));
                    }
                    if toutes {
                        // Repris de la mémoire, ou cherchés et rangés
                        let garde = mem.zip(k);
                        let memorise = garde.and_then(|(m, k)| {
                            let mut m = m.lock().ok()?;
                            let t = m.tour;
                            m.communes.prendre(k, t)
                        });
                        let (communes, identiques) = memorise.unwrap_or_else(|| {
                        let mut communes = Vec::new();
                        let mut identiques = false;
                        let et = arbre.etapes.iter().find(|x| &x.id == id);
                        if let Some(et) = et.filter(|x| matches!(x.genre.as_str(), "union" | "subtract" | "intersect" | "xor")) {
                            let renvoi = |k: &str| et.renvois.iter().find(|r| r.0 == k).and_then(|r| volume(&r.1));
                            if let (Some(a), Some(b)) = (renvoi("a"), renvoi("b")) {
                                communes = diagnostic::faces_communes(a, b);
                                let proches = |x: f64, y: f64| (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0);
                                let mesure = |v: &Volume| {
                                    let (ps, tris) = crate::booleens::triangles(v);
                                    tris.iter().map(|t| {
                                        let [p, q, r] = t.map(|i| ps[i]);
                                        p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0]) + p[2] * (q[0] * r[1] - q[1] * r[0])
                                    }).sum::<f64>() / 6.0
                                };
                                identiques = proches(mesure(a), mesure(b))
                                    && match (diagnostic::boite(a), diagnostic::boite(b)) {
                                        (Some((la, ha)), Some((lb, hb))) => (0..3).all(|k| proches(la[k], lb[k]) && proches(ha[k], hb[k])),
                                        _ => false,
                                    };
                            }
                        }
                        if let Some((m, k)) = garde {
                            if let Ok(mut m) = m.lock() {
                                let t = m.tour;
                                m.communes.ranger(k, id, (communes.clone(), identiques), t);
                            }
                        }
                        (communes, identiques)
                        });
                        let boite_brique = if ancetres(&arbre, id).iter().any(|x| transformee(x)) {
                            let garde = mem.zip(k.map(|k| cle_en_place(&arbre, id, k)));
                            let memorisee = garde.and_then(|(m, k)| {
                                let mut m = m.lock().ok()?;
                                let t = m.tour;
                                m.boites.prendre(k, t)
                            });
                            memorisee.unwrap_or_else(|| {
                                let b = en_place(&arbre, id, v.clone()).as_ref().and_then(diagnostic::boite);
                                if let Some((m, k)) = garde {
                                    if let Ok(mut m) = m.lock() {
                                        let t = m.tour;
                                        m.boites.ranger(k, id, b, t);
                                    }
                                }
                                b
                            })
                        } else {
                            None
                        };
                        par_etape.push(InfoEtape { id: id.clone(), diagnostic: d, boite: diagnostic::boite(v), boite_brique, communes, identiques });
                    }
                }
            }
            // Le niveau 0 mis en cache (une brique enregistrée du catalogue)
            if let Some(c) = cache.as_ref().filter(|c| c.ecrire && !arrete() && (e.volume.is_some() || !e.surfaces.is_empty())) {
                if let Err(x) = crate::lod::ecrire(&c.chemin, &c.empreinte, e.volume.as_ref(), &e.surfaces, &crate::modele::aspects_de(&arbre), &palette, diag.as_ref(), &e.remarques) {
                    crate::android::log(&format!("cache des rendus : {x}"));
                }
            }
            Some(Rendu { maillage, remarques: e.remarques, diagnostic: diag, etapes_en_defaut, par_etape, ouvertes: e.ouvertes, ..Default::default() })
        })
        .unwrap_or_else(|_| Some(Rendu { remarques: vec!["le calcul a échoué".into()], ..Default::default() }));
        // Arrêté : rien de plus (le rendu montré reste, en attendant le suivant)
        let Some(rendu) = rendu.filter(|_| !arrete()) else { return };
        if let Ok(mut x) = r.lock() {
            *x = Some(Rendu { duree: t0.elapsed().as_secs_f32(), ..rendu });
        }
    });
    res
}

/// Ce que le moteur de rendu doit dessiner sous l'interface.
#[derive(Clone)]
pub struct Scene {
    pub workspace: Rect,
    /// Une vue par cellule.
    pub vues: Vec<Vue3d>,
    /// Le fond de l'écran, que la 3D laisse voir.
    pub fond: Color,
    pub color: [f32; 3],
    pub tint: f32,
}

#[derive(Clone, Copy)]
struct Camera {
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: [f32; 3],
    /// En trackball (7.10) : l'orientation libre de la caméra, un quaternion
    /// (x, y, z, w) qui porte ses axes (droite, haut, arrière) dans le monde ;
    /// lacet et tangage suivent alors la direction du regard. Aucune : l'orbite
    /// autour de Y.
    boule: Option<[f32; 4]>,
}

/// La vue d'accueil, en trackball par défaut (7.20) : l'orientation de l'orbite
/// (lacet 0,65, tangage 0,45) en quaternion.
const HOME: Camera = Camera { yaw: 0.65, pitch: 0.45, dist: 6.0, target: [0.0, 0.0, 0.0], boule: Some([-0.211426906, 0.311260323, 0.071239822, 0.923764344]) };

/// Le quaternion d'une rotation d'angle `t` autour de l'axe unitaire `a`.
fn quat_axe(a: [f32; 3], t: f32) -> [f32; 4] {
    let (s, c) = (t / 2.0).sin_cos();
    [a[0] * s, a[1] * s, a[2] * s, c]
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_norme(q: [f32; 4]) -> [f32; 4] {
    let n = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    q.map(|x| x / n)
}

/// Le vecteur `v` tourné par le quaternion unitaire `q`.
fn quat_tourner(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let croix = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = croix(u, v).map(|x| 2.0 * x);
    let ut = croix(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + ut[i])
}

impl Camera {
    /// Les axes de la caméra dans le monde : droite, haut, arrière (du point visé
    /// vers l'œil).
    fn axes(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        match self.boule {
            Some(q) => (quat_tourner(q, [1.0, 0.0, 0.0]), quat_tourner(q, [0.0, 1.0, 0.0]), quat_tourner(q, [0.0, 0.0, 1.0])),
            None => {
                let (sy, cy, sp, cp) = (self.yaw.sin(), self.yaw.cos(), self.pitch.sin(), self.pitch.cos());
                ([cy, 0.0, -sy], [-sy * sp, cp, -cy * sp], [sy * cp, sp, cy * cp])
            }
        }
    }

    /// L'orientation de l'orbite (lacet autour de Y, puis tangage) en quaternion.
    fn quat_orbite(&self) -> [f32; 4] {
        quat_mul(quat_axe([0.0, 1.0, 0.0], self.yaw), quat_axe([1.0, 0.0, 0.0], -self.pitch))
    }

    /// Lacet et tangage d'après la direction du regard (en trackball).
    fn suivre_regard(&mut self) {
        let (_, _, ar) = self.axes();
        self.pitch = ar[1].clamp(-1.0, 1.0).asin().clamp(-1.5, 1.5);
        if ar[0].abs() + ar[2].abs() > 1e-6 {
            self.yaw = ar[0].atan2(ar[2]);
        }
    }

    /// Passe en trackball (la vue part d'où elle est) ou revient à l'orbite (la
    /// direction du regard gardée, l'horizon remis d'aplomb).
    fn trackball(&mut self, oui: bool) {
        match (oui, self.boule.is_some()) {
            (true, false) => self.boule = Some(self.quat_orbite()),
            (false, true) => {
                self.suivre_regard();
                self.boule = None;
            }
            _ => {}
        }
    }

    /// Un glisser d'orbite (dx, dy en pixels) : en orbite, lacet et tangage
    /// bornés ; en trackball, autour des axes de l'écran, sans butée.
    fn tourner(&mut self, dx: f32, dy: f32) {
        match self.boule {
            None => {
                self.yaw -= dx * 0.008;
                self.pitch = (self.pitch + dy * 0.008).clamp(-1.5, 1.5);
            }
            Some(q) => {
                let q = quat_mul(quat_mul(q, quat_axe([0.0, 1.0, 0.0], -dx * 0.008)), quat_axe([1.0, 0.0, 0.0], -dy * 0.008));
                self.boule = Some(quat_norme(q));
                self.suivre_regard();
            }
        }
    }

    /// Prend la vue `cam` (un cadrage, une vue posée) en gardant le mode : en
    /// trackball, l'orientation de `cam` devient celle de la boule.
    fn poser(&mut self, mut cam: Camera) {
        cam.boule = self.boule.map(|_| cam.boule.unwrap_or_else(|| cam.quat_orbite()));
        *self = cam;
    }
}
const FOV: f32 = 45.0;
/// Les distances de la caméra au point visé, au plus près et au plus loin.
const DIST: (f32, f32) = (0.2, 80.0);

pub struct App {
    pub shell: Shell,
    /// Le panneau montré de chaque côté : [début, fin]. Il reste affiché pendant que
    /// son côté se referme.
    contenus: [Option<Panneau>; 2],
    /// L'apparence de l'interface.
    pub theme: Theme,
    /// Le clavier virtuel, et le champ d'essai du panneau Interface.
    pub clavier: Clavier,
    essai: Edition,
    onglet_interface: usize,
    /// Le catalogue lu dans le stockage de Briques.
    pub catalogue: Option<Catalogue>,
    /// Le pavage en cellules, les verses (jamais retirés : un indice reste valable),
    /// ce qui appartient à chaque cellule, et la cellule active.
    surface: Surface,
    pub verses: Vec<Verse>,
    cellules: HashMap<CelluleId, Cellule>,
    active: CelluleId,
    /// Les rendus calculés, par brique, et le calcul en cours (une brique à la fois).
    rendus: HashMap<String, Arc<Rendu>>,
    /// Ce que les calculs des copies de travail gardent d'une fois sur l'autre (les
    /// volumes et les diagnostics des étapes, par empreinte), et la signature de
    /// chaque rendu de copie : ce dont il dépend (empreinte de la racine, de
    /// l'étape, teintes). Une révision de même signature reprend le rendu d'avant.
    memoire: Arc<Mutex<csg::Memoire>>,
    signatures: HashMap<String, u64>,
    /// La brique dont le catalogue montre le détail quand la cellule active montre une
    /// construction.
    detail: Option<String>,
    /// Ce que le stockage a à signaler (conversion, refus, verrou…).
    bilan_import: Option<String>,
    /// Les fichiers OBJ de `Briques/import`, relus avec le catalogue.
    import_fichiers: Vec<String>,
    /// Le dernier fichier analysé, avec l'échelle et l'origine choisies.
    import_analyse: Option<crate::import::Analyse>,
    /// Les lignes `source` du stockage ont été effacées (une fois par lancement).
    sources_oubliees: bool,
    /// Le numéro de la prochaine copie de travail du modeleur.
    prochaine_edition: u64,
    /// Le champ du modeleur en cours de saisie.
    saisie: Option<Saisie>,
    /// La copie de travail dont l'abandon attend confirmation.
    abandon: Option<u64>,
    /// Le résultat du dernier enregistrement du modeleur.
    avis_modeleur: Option<String>,
    /// Le résultat de la dernière mise à jour des copies, dans la Nomenclature
    /// (3.30) : (verse, date de l'assemblage après la mise à jour, texte) ; il
    /// s'efface dès que l'assemblage change.
    avis_nomenclature: Option<(usize, String, String)>,
    /// Par cellule Étapes : la copie et l'étape choisie au dernier dessin ; quand
    /// elles changent, la liste défile pour montrer l'étape et ses champs.
    vu: HashMap<CelluleId, (u64, Option<String>)>,
    /// Le menu de structure ouvert : la cellule, l'étape, le menu.
    structure: Option<(CelluleId, String, Menu)>,
    /// La ligne choisie dans les cellules Recette, et le menu ouvert sous elle.
    ligne_recette: Option<recette::LigneChoisie>,
    menu_recette: Option<recette::MenuRecette>,
    /// Pour les ids des étapes neuves.
    graine: u64,
    /// La brique ou la construction (son id) dont la mise à la corbeille attend
    /// confirmation.
    jeter: Option<String>,
    /// L'aspect choisi du panneau Aspects, son avis, et sa suppression demandée
    /// (en attente de confirmation).
    aspect_choisi: Option<String>,
    avis_aspects: Option<String>,
    jeter_aspect: bool,
    edition_couleur: Option<EditionCouleur>,
    /// Le sélecteur d'aspect déplié du mode Recette : (verse, étape ; "" : la brique).
    aspect_deplie: Option<(usize, String)>,
    /// Après un geste de la Recette : amener à l'écran la ligne choisie et son
    /// atelier (ce que le geste a créé ou changé).
    amener_recette: bool,
    /// Le diagramme de l'arbre, dans l'en-tête de la Recette : déplié.
    diagramme_ouvert: bool,
    /// Les tags que le panneau Briques demande (4.70) : une brique doit les porter
    /// tous ; vide, aucun filtre.
    filtre_tags: Vec<String>,
    /// Le filtre par tags du panneau Briques : déplié.
    filtre_ouvert: bool,
    /// Les tags proposés sous le champ des tags (Étapes, Recette) : dépliés.
    proposes_ouverts: bool,
    /// Les familles proposées sous le champ de la famille (7.40) : dépliées.
    familles_ouvertes: bool,
    /// Les branches dépliées de l'arbre du panneau Briques (7.40), par chemin ;
    /// gardées dans espace.txt.
    branches_ouvertes: HashSet<String>,
    /// La brique choisie dont l'arbre a déjà déplié les branches (7.40) : une
    /// brique nouvellement choisie déplie les siennes une fois.
    branches_de: Option<String>,
    /// Une image de plus à dessiner sans attendre un événement : la vue a bougé
    /// après le dessin de celle-ci (l'amener de la Recette).
    image_de_plus: bool,
    /// La procédure choisie des cellules Procédures et Aperçu, les valeurs d'essai
    /// de chaque procédure (paramètre → valeur ; `echelle`), l'aperçu calculé et
    /// celui en calcul (clé, résultat, arrêt).
    procedure_choisie: Option<String>,
    essais: HashMap<String, HashMap<String, String>>,
    apercu: Option<procedures::Apercu>,
    apercu_calcul: Option<(String, Arc<Mutex<Option<procedures::Apercu>>>, Arc<std::sync::atomic::AtomicBool>)>,
    avis_procedures: Option<String>,
    /// La copie de travail du profil choisi (panneau Profils, mode Profil), ce qui
    /// y est choisi, le cadrage de chaque cellule Profil, le pas de la grille (mm),
    /// l'avis du dernier geste, la corbeille demandée.
    profil_copie: Option<CopieProfil>,
    profil_choix: Option<ChoixProfil>,
    profil_vues: HashMap<CelluleId, VueProfil>,
    profil_pas: f64,
    /// Le calque (1.70) : la photo lue, celle à lire (nom, chemin), un échec de
    /// lecture (nom, raison), masqué, la liste des photos ouverte, le calage en
    /// cours (ses points A et B) et ses options, le déplacement au doigt.
    calque_photos: Vec<Arc<Photo>>,
    calque_num: u64,
    calque_demande: Option<(String, PathBuf)>,
    calque_echecs: Vec<(String, String)>,
    calque_masque: bool,
    calque_liste: Option<Vec<String>>,
    profil_calage: Option<Vec<crate::profil::P>>,
    calage_horizontale: bool,
    calage_origine: bool,
    profil_deplacer: bool,
    profil_doigt: Option<profils::DoigtProfil>,
    /// La forme cotée en réglage dans l'éditeur de profil.
    profil_forme: Option<profils::FormeProfil>,
    /// Le point en attente d'insertion dans un profil : son segment et sa
    /// distance (mm) depuis le début du segment (2.50).
    profil_insertion: Option<(usize, f64)>,
    /// La métrologie des vues 3D (3.00) : cellules où l'outil est armé, mesures,
    /// repères.
    metro: metrologie::Metrologie,
    avis_profils: Option<String>,
    jeter_profil: bool,
    /// La copie de travail du réseau choisi (panneau Profils et réseaux, mode
    /// Réseau), ce qui y est choisi, le sommet qui attend d'être relié, le pas de
    /// la grille (mm), l'avis du dernier geste, la corbeille demandée, le doigt
    /// posé dans une vue Réseau, la densité d'écran (pour le pilote).
    reseau_copie: Option<CopieReseau>,
    reseau_choix: Option<ChoixReseau>,
    reseau_relier: Option<usize>,
    /// Le prochain toucher dans la vue Réseau choisit le slot de repère du calque
    /// de construction (6.40).
    reseau_choix_slot: bool,
    /// De même dans la toile du profil (6.80).
    profil_choix_slot: bool,
    /// La liste des réseaux ouverte, pour le plan de section du calque (6.90).
    profil_fond_liste: bool,
    /// La section du balayage dont la liste des profils est ouverte (6.50).
    reseau_section: Option<usize>,
    reseau_pas: f64,
    avis_reseaux: Option<String>,
    jeter_reseau: bool,
    reseau_doigt: Option<DoigtReseau>,
    reseau_dp: f32,
    /// La copie de travail du maillage choisi (mode Maillage, 5.10), l'avis du
    /// dernier geste, la corbeille demandée, l'unité des fichiers OBJ à importer
    /// (rang dans `maille::UNITES`), l'import déplié.
    maille_copie: Option<CopieMaille>,
    avis_maillages: Option<String>,
    /// L'origine d'une brique faite d'un maillage (5.50).
    maille_origine: crate::import::Origine,
    jeter_maille: bool,
    maille_unite: usize,
    maille_import: bool,
    /// Les résumés des maillages de la bibliothèque, par (id, triangles, sommets).
    maille_resumes: Vec<((String, usize, usize), String)>,
    /// Les sections repliées du panneau Profils, réseaux et maillages (5.10.1).
    bib_plis: [bool; 3],
    /// Les calques des vues d'axe : le calage en cours (son plan, ses points A
    /// et B), la photo qu'un doigt glisse, la photo masquée, la liste ouverte.
    reseau_calage: Option<(crate::reseau::Plan, Vec<[f64; 2]>)>,
    reseau_deplacer: bool,
    reseau_calque_masque: bool,
    reseau_calque_liste: Option<Vec<String>>,
    /// Le résultat du dernier geste des panneaux Briques et Constructions (création,
    /// corbeille).
    avis_catalogue: Option<String>,
    /// Les axes du Modeleur : longueur, pas des graduations, taille des
    /// graduations (rapport au pas), comme « axes », « grad », « ratio » de rBang.
    gizmo: [f64; 3],
    /// Le choix du type du slot choisi est ouvert.
    choix_type: bool,
    /// L'angle des liens « tourner » des slots, en degrés.
    angle_slot: f64,
    /// La copie de travail de la méca, le type ou la liaison choisi, l'avis du
    /// dernier geste, l'abandon à confirmer, la paire en cours de choix (son
    /// premier type une fois touché).
    meca_copie: Option<CopieMeca>,
    /// La copie de travail Méca gardée a été reprise (5.90).
    meca_reprise: bool,
    meca_choix: Option<String>,
    /// Le mode Assembleur : la brique saisie et sa cible, l'avis de la dernière
    /// pose, le slot choisi d'un toucher dans chaque cellule (rang d'instance, id).
    glisse: Option<Glisse>,
    avis_assemblage: Option<String>,
    /// Mode Graphe : le niveau de détail de l'export GLB, et l'avis du dernier
    /// export (son verse) (6.20).
    glb_niveau: usize,
    avis_glb: Option<(usize, String)>,
    /// Mode Assembleur : la brique sélectionnée de chaque cellule, et sa jonction.
    selection: HashMap<CelluleId, Selection>,
    /// Mode Graphe : le déplacement et le zoom de chaque cellule, et la classe
    /// touchée de chaque verse.
    vues_graphe: HashMap<CelluleId, (f32, f32, f32)>,
    classe_choisie: HashMap<usize, usize>,
    /// La liaison choisie de chaque verse : (la classe d'où on la voit, son rang
    /// d'arête), pour déplacer ce qu'elle entraîne.
    liaison_choisie: HashMap<usize, (usize, usize)>,
    /// Le moteur de chaque verse (4.30) : la liaison choisie entraînée en continu.
    moteurs: HashMap<usize, assembleur::Moteur>,
    /// Le verse dont le brouillon est à écrire quand les doigts se lèvent.
    brouillon_a_ecrire: Option<usize>,
    /// Les maillages blanchis des briques sélectionnées, et les cadrans.
    blancs: std::cell::RefCell<HashMap<usize, (Arc<Maillage>, Arc<Maillage>)>>,
    cadrans: std::cell::RefCell<HashMap<String, Arc<Maillage>>>,
    avis_meca: Option<String>,
    abandon_meca: bool,
    paire: Option<Option<String>>,
    /// Le choix du modèle d'une nouvelle liaison est ouvert (panneau Méca, 4.10).
    choix_modele: bool,
    /// Les sections repliées du panneau Méca (4.80) : types de slots, liaisons,
    /// et dans la liaison choisie : emboîte, ddl simulation, ddl assemblage.
    meca_plis: [bool; 5],
    calcul: Option<(String, Arc<Mutex<Option<Rendu>>>)>,
    /// Le compte des changements d'aspects, et sa valeur au lancement du calcul :
    /// un rendu lancé avant un changement est reteint à son arrivée.
    teintes: u64,
    teintes_du_calcul: u64,
    /// Le début du calcul en cours et son avancement, pour la barre de
    /// l'application.
    debut_calcul: Option<std::time::Instant>,
    avancement: Option<Arc<csg::Suivi>>,
    /// Arrête les diagnostics du calcul en cours quand une autre brique attend.
    annule: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// Le calcul de fond des niveaux de détail : ce qu'il fait, et s'il a fini ; les
    /// (clé, niveau) déjà vus pendant cette session.
    lod_tache: Option<TacheLod>,
    lod_vus: HashSet<(String, usize)>,
    /// Les en-têtes des fichiers en cache déjà lus, par (id, niveau, empreinte) ;
    /// oubliés quand le calcul de fond en écrit un.
    lod_entetes: HashMap<(String, usize, String), Option<(usize, Option<diagnostic::Diagnostic>)>>,
    /// L'empreinte de chaque brique enregistrée (sa clé de rendu) à chaque niveau :
    /// la calculer réécrit toute la brique en texte, maillages compris.
    empreintes: HashMap<(String, usize), String>,
    /// Les diagnostics dépliés du panneau Briques : (id de brique, niveau).
    deplies: HashSet<(String, usize)>,
    /// L'accès à tous les fichiers est accordé, et la racine du stockage partagé.
    pub acces: bool,
    pub racine: Option<PathBuf>,
    /// Où les réglages sont enregistrés, et leur dossier (celui du pilote aussi).
    pub fichier_reglages: Option<String>,
    pub dossier: Option<PathBuf>,
    /// Le pilotage garde son armement d'un lancement à l'autre ; il était armé.
    pub pilote_memorise: bool,
    pub pilote_arme: bool,
    /// L'heure (heures, minutes) et la batterie (niveau, en charge), données par le
    /// système ; rien hors d'Android.
    pub heure: Option<(u8, u8)>,
    pub batterie: Option<(u8, bool)>,
    scrolls: Scrolls,
}

fn cote(s: Side) -> usize {
    if s == Side::Start {
        0
    } else {
        1
    }
}

impl App {
    pub fn new(dp: f32) -> App {
        App {
            shell: Shell::new(dp),
            contenus: [None; 2],
            theme: Theme::default(),
            clavier: Clavier::default(),
            essai: Edition::default(),
            onglet_interface: 0,
            catalogue: None,
            surface: Surface::new(0),
            verses: vec![Verse::vide("Verse 1".into())],
            cellules: HashMap::from([(1, Cellule { verse: 0, cam: HOME, cadree: None, eclairage: Eclairage::Standard, axes: true, verrou: false, vue_axe: None, fond: None })]),
            active: 1,
            rendus: HashMap::new(),
            memoire: Arc::default(),
            signatures: HashMap::new(),
            detail: None,
            bilan_import: None,
            import_fichiers: Vec::new(),
            import_analyse: None,
            sources_oubliees: false,
            prochaine_edition: 1,
            saisie: None,
            abandon: None,
            avis_modeleur: None,
            avis_nomenclature: None,
            vu: HashMap::new(),
            structure: None,
            ligne_recette: None,
            menu_recette: None,
            graine: maintenant_ms(),
            jeter: None,
            aspect_choisi: None,
            avis_aspects: None,
            jeter_aspect: false,
            edition_couleur: None,
            aspect_deplie: None,
            amener_recette: false,
            diagramme_ouvert: true,
            filtre_tags: Vec::new(),
            filtre_ouvert: false,
            proposes_ouverts: false,
            familles_ouvertes: false,
            branches_ouvertes: HashSet::new(),
            branches_de: None,
            image_de_plus: false,
            procedure_choisie: None,
            essais: HashMap::new(),
            apercu: None,
            apercu_calcul: None,
            avis_procedures: None,
            profil_copie: None,
            profil_choix: None,
            profil_vues: HashMap::new(),
            profil_pas: 1.0,
            calque_photos: Vec::new(),
            calque_num: 0,
            calque_demande: None,
            calque_echecs: Vec::new(),
            calque_masque: false,
            calque_liste: None,
            profil_calage: None,
            calage_horizontale: true,
            calage_origine: false,
            profil_deplacer: false,
            profil_doigt: None,
            profil_forme: None,
            profil_insertion: None,
            metro: Default::default(),
            avis_profils: None,
            jeter_profil: false,
            reseau_copie: None,
            reseau_choix: None,
            reseau_relier: None,
            reseau_choix_slot: false,
            profil_choix_slot: false,
            profil_fond_liste: false,
            reseau_section: None,
            reseau_pas: 10.0,
            reseau_calage: None,
            reseau_deplacer: false,
            reseau_calque_masque: false,
            reseau_calque_liste: None,
            avis_reseaux: None,
            jeter_reseau: false,
            reseau_doigt: None,
            reseau_dp: dp,
            maille_copie: None,
            avis_maillages: None,
            maille_origine: crate::import::Origine::Base,
            jeter_maille: false,
            maille_unite: 0,
            maille_import: false,
            maille_resumes: Vec::new(),
            bib_plis: [false; 3],
            avis_catalogue: None,
            gizmo: GIZMO,
            choix_type: false,
            angle_slot: 90.0,
            meca_copie: None,
            meca_reprise: false,
            meca_choix: None,
            glisse: None,
            avis_assemblage: None,
            glb_niveau: 0,
            avis_glb: None,
            selection: HashMap::new(),
            vues_graphe: HashMap::new(),
            classe_choisie: HashMap::new(),
            liaison_choisie: HashMap::new(),
            moteurs: HashMap::new(),
            brouillon_a_ecrire: None,
            blancs: Default::default(),
            cadrans: Default::default(),
            avis_meca: None,
            abandon_meca: false,
            paire: None,
            choix_modele: false,
            meca_plis: [false; 5],
            calcul: None,
            teintes: 0,
            teintes_du_calcul: 0,
            debut_calcul: None,
            avancement: None,
            annule: None,
            lod_tache: None,
            lod_vus: HashSet::new(),
            lod_entetes: HashMap::new(),
            empreintes: HashMap::new(),
            deplies: HashSet::new(),
            acces: false,
            racine: None,
            fichier_reglages: None,
            dossier: None,
            pilote_memorise: false,
            pilote_arme: false,
            heure: None,
            batterie: None,
            scrolls: Scrolls::new(),
        }
    }

    /// Vrai s'il faut redessiner sans attendre un événement.
    pub fn animating(&self) -> bool {
        self.image_de_plus || !self.moteurs.is_empty() || self.shell.animating() || self.clavier.anime() || self.calcul.is_some() || self.apercu_calcul.is_some() || self.en_attente()
    }

    /// Les réglages de l'interface à enregistrer.
    pub fn reglages(&self) -> Reglages {
        Reglages {
            theme: self.theme,
            clavier: self.clavier.reglages,
            pilote_memorise: self.pilote_memorise,
            pilote_arme: self.pilote_memorise && crate::pilote::arme(),
        }
    }

    /// Applique des réglages relus.
    pub fn appliquer(&mut self, r: Reglages) {
        self.theme = r.theme;
        self.clavier.reglages = r.clavier;
        self.pilote_memorise = r.pilote_memorise;
        self.pilote_arme = r.pilote_arme;
    }

    fn panel(&self, s: Side) -> &crate::shell::Panel {
        if s == Side::Start {
            &self.shell.start
        } else {
            &self.shell.end
        }
    }

    /// Le panneau `p` est-il ouvert ?
    pub fn ouvert(&self, p: Panneau) -> bool {
        PANNEAUX.iter().find(|e| e.0 == p).is_some_and(|e| self.contenus[cote(e.1)] == Some(p) && self.panel(e.1).open)
    }

    /// Une pastille ouvre son panneau, ou referme son côté s'il le montre déjà.
    pub fn basculer(&mut self, p: Panneau) {
        let Some(&(_, side, _, _)) = PANNEAUX.iter().find(|e| e.0 == p) else { return };
        let ouvert = self.ouvert(p);
        self.contenus[cote(side)] = Some(p);
        let panel = if side == Side::Start { &mut self.shell.start } else { &mut self.shell.end };
        panel.open = !ouvert;
    }

    /// Relit le stockage de Briques : briques, méca, constructions. Les rendus restent :
    /// leur clé porte la date de la brique.
    pub fn relire(&mut self) {
        // Des fichiers changés à la main gardent leur date : les empreintes se refont
        self.empreintes.clear();
        if let Some(d) = &self.dossier {
            self.import_fichiers = crate::import::fichiers(d);
            let st = Stock::new(d);
            // Une fois : les lignes `source` des fichiers d'avant la 0.39 s'effacent
            if !self.sources_oubliees {
                self.sources_oubliees = true;
                let n = st.oublier_sources();
                if n > 0 {
                    self.bilan_import = Some(format!("{n} fichiers du stockage n'indiquent plus leur source : tout est à Briques."));
                }
                let n = st.convertir_couleurs();
                if n > 0 {
                    self.avis_aspects = Some(format!("La couleur de {n} briques est devenue un aspect (« rouge 9e0000 »…) : renomme-les ou règle-les ici."));
                }
            }
            self.catalogue = Some(Catalogue::du_stock(&st));
            // Une fois : la copie de travail Méca gardée avant la relance (5.90)
            if !self.meca_reprise {
                self.meca_reprise = true;
                self.reprendre_meca();
            }
        }
    }

    /// Donne aux verses lus dans espace.txt leur construction ou leur brouillon ;
    /// garde les assemblages libres à jour du catalogue.
    fn suivre_constructions(&mut self) {
        let Some(c) = &self.catalogue else { return };
        let mut effaces = Vec::new();
        for v in &mut self.verses {
            // Une construction en cours de modification se lit dans les brouillons ;
            // celui d'un assemblage parti de rien (d'avant la 0.52) en redevient un
            // libre, et son fichier s'efface
            if let (true, Some(id), Some(d)) = (v.brouillon, &v.a_charger, &self.dossier) {
                match Stock::new(d).lire_brouillon(id) {
                    Ok(mut k) => {
                        if v.origine.is_none() {
                            effaces.push(k.id.clone());
                            k.id.clear();
                            v.brouillon = false;
                        }
                        v.assemblage = Arc::new(k);
                    }
                    Err(e) => {
                        crate::android::log(&format!("brouillon {id} : {e}"));
                        v.brouillon = false;
                    }
                }
                v.a_charger = None;
                continue;
            }
            if let Some(id) = &v.a_charger {
                if let Some(k) = c.constructions.iter().find(|k| &k.id == id) {
                    v.assemblage = Arc::new(k.clone());
                    v.a_charger = None;
                }
                continue;
            }
            // Un assemblage libre suit le catalogue : ses copies sont refaites dès
            // qu'une brique posée y a changé (ou y manquait) ; une brique sortie du
            // catalogue garde sa dernière copie
            if !v.libre() {
                continue;
            }
            let k = &v.assemblage;
            let perimee = k.instances.iter().any(|i| match (c.brique(&i.brique), k.briques.iter().find(|b| b.id == i.brique)) {
                (Some(x), Some(b)) => x.modifiee != b.modifiee,
                (Some(_), None) => true,
                _ => false,
            });
            if perimee {
                let sources: Vec<Brique> = c.briques().iter().chain(&c.sans_csg).chain(&k.briques).cloned().collect();
                stock::completer(Arc::make_mut(&mut v.assemblage), &sources, c.meca(), &[], &c.aspects);
            }
        }
        if let Some(d) = &self.dossier {
            for id in effaces {
                Stock::new(d).effacer_brouillon(&id);
            }
        }
    }

    /// Modifie un champ de l'étape `etape` de la copie de travail du verse `vi` ; une
    /// révision de plus si la valeur change.
    fn modifier(&mut self, vi: usize, etape: &str, champ: &Champ, texte: &str) -> Result<(), String> {
        if let Champ::NomMeca | Champ::Ddl(..) = champ {
            return self.modifier_meca(etape, champ, texte);
        }
        if let Champ::Aspect(j) = champ {
            return self.modifier_aspect(etape, *j, texte);
        }
        if let Champ::NomProfil | Champ::PointProfil(_) | Champ::ControleProfil(..) | Champ::Calage | Champ::FormeProfil(_) | Champ::InsertionProfil = champ {
            return self.modifier_profil(etape, champ, texte);
        }
        if let Champ::NomReseau | Champ::NomSommet | Champ::PositionSommet(_) | Champ::Cintrage | Champ::SectionPosition(_) | Champ::SectionEchelle(_) | Champ::SectionRotation(_) | Champ::CalageReseau = champ {
            return self.modifier_reseau(etape, champ, texte);
        }
        if let Champ::NomMaille | Champ::PlanMaille = champ {
            return self.modifier_maille(etape, champ, texte);
        }
        if let Champ::Procedure(j) = champ {
            let nom = self.procedure(etape).and_then(|p| p.parametres.get(*j)).map(|x| x.nom.clone()).ok_or("paramètre introuvable")?;
            return self.valeur_procedure(etape, &nom, texte);
        }
        if let Champ::ValeurProcedure(j) = champ {
            let nom = self
                .verses
                .get(vi)
                .and_then(|v| v.edition.as_ref())
                .and_then(|e| e.brique.csg.as_ref())
                .and_then(|a| a.etape(etape).and_then(|et| a.procedure(&et.procedure)))
                .and_then(|p| p.parametres.get(*j))
                .map(|x| x.nom.clone())
                .ok_or("paramètre introuvable")?;
            return self.valeur_etape(vi, etape, &nom, texte);
        }
        if *champ == Champ::NomConstruction {
            let m = self.renommer_construction(etape, texte)?;
            self.avis_catalogue = Some(m);
            return Ok(());
        }
        if *champ == Champ::NomAssemblage {
            let m = self.renommer_assemblage(vi, texte)?;
            self.avis_assemblage = Some(m);
            return Ok(());
        }
        if *champ == Champ::Angle {
            let x = lire_nombre(texte)?;
            if x == 0.0 || x.abs() > 360.0 {
                return Err("l'angle va de -360 à 360°, sans 0".into());
            }
            self.angle_slot = x;
            return Ok(());
        }
        if let Champ::Axes(j) = champ {
            let x: f64 = texte.trim().replace(',', ".").parse().map_err(|_| format!("« {} » n'est pas un nombre", texte.trim()))?;
            let mut g = self.gizmo;
            g[*j] = x;
            gizmo_valide(g)?;
            self.gizmo = g;
            return Ok(());
        }
        let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("plus de copie de travail")?;
        if *champ == Champ::NomBrique {
            let t = texte.trim();
            if t.is_empty() {
                return Err("le nom de la brique ne peut pas être vide".into());
            }
            if e.brique.nom != t {
                e.brique.nom = t.into();
                e.revision += 1;
                self.abandon = None;
            }
            return Ok(());
        }
        if *champ == Champ::TagsBrique {
            let t = crate::modele::lire_tags(texte);
            if e.brique.tags != t {
                e.brique.tags = t;
                e.revision += 1;
                self.abandon = None;
            }
            return Ok(());
        }
        if *champ == Champ::FamilleBrique {
            let t = crate::modele::lire_famille(texte);
            if e.brique.famille != t {
                e.brique.famille = t;
                e.revision += 1;
                self.abandon = None;
            }
            return Ok(());
        }
        if let Champ::Position(_) | Champ::Repetition(..) = champ {
            let s = e.brique.slots.iter_mut().find(|x| x.id == etape).ok_or("slot introuvable")?;
            let avant = s.clone();
            // Un champ touché sans être changé : rien à appliquer (son texte peut
            // arrondir la valeur)
            let actuelle = match *champ {
                Champ::Position(k) => Some(s.position[k]),
                Champ::Repetition(r, j) if j > 0 => s.repetitions.get(r).map(|x| x.pas[j - 1]),
                _ => None,
            };
            if actuelle.is_some_and(|v| fin(v) == texte.trim()) {
                return Ok(());
            }
            let x = lire_nombre(texte)?;
            match *champ {
                Champ::Position(k) => s.position[k] = x,
                Champ::Repetition(r, 0) => {
                    if x.fract() != 0.0 || !(1.0..=100.0).contains(&x) {
                        return Err("le nombre de répétitions est un entier de 1 à 100".into());
                    }
                    s.repetitions.get_mut(r).ok_or("répétition introuvable")?.nombre = x as u32;
                }
                Champ::Repetition(r, j) => s.repetitions.get_mut(r).ok_or("répétition introuvable")?.pas[j - 1] = x,
                _ => {}
            }
            if *s != avant {
                e.revision += 1;
                self.abandon = None;
            }
            return Ok(());
        }
        let et = e.brique.csg.as_mut().and_then(|a| a.etapes.iter_mut().find(|x| x.id == etape)).ok_or("étape introuvable")?;
        let avant = et.clone();
        appliquer_champ(et, champ, texte)?;
        if *et != avant {
            e.revision += 1;
            self.abandon = None;
        }
        Ok(())
    }

    /// Les axes du Modeleur dans la cellule `f` (rectangle `c`) : à l'origine CSG de
    /// la brique, X, Y, Z gradués (demi-axes négatifs pâles), et dans le coin bas
    /// gauche un repère d'orientation qui tourne avec la vue ; le toucher montre ou
    /// cache les axes. Dessinés par-dessus la brique, comme le mode « x-ray » de
    /// rBang.
    fn dessiner_axes(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let Some(cel) = self.cellules.get(&f) else { return };
        let (view, mvp, _) = vue(&cel.cam, c);
        let (dp, couleurs) = (cx.dp, cx.couleurs());
        let avec_alpha = |col: Color, a: f32| -> Color { [col[0], col[1], col[2], (col[3] as f32 * a) as u8] };
        cx.clip(Some(c));
        // Le mode Maillage (5.60) : à l'origine de la future brique, et une croix
        // à celle du fichier
        let maillage = self.mode(f) == MODE_MAILLAGE;
        let (origine, fichier) = if maillage {
            match self.origines_maillage() {
                Some((o, x)) => (Some(o), Some(x)),
                None => (None, None),
            }
        } else {
            let decalage = self
                .verse_de(f)
                .and_then(|v| v.edition.as_ref())
                .and_then(|e| self.rendus.get(&self.cle_prete(e.cle())))
                .and_then(|r| r.maillage.as_ref())
                .map(|m| m.decalage);
            (decalage.map(|d| [-d[0], -d[1], -d[2]]), None)
        };
        if let (true, Some(o)) = (cel.axes, origine) {
            let [l, pas, taille] = self.gizmo;
            // Un point de la scène à l'écran, avec sa profondeur ; rien derrière l'œil
            let proj = |p: [f32; 3]| -> Option<([f32; 2], f32)> {
                let x = mvp[0] * p[0] + mvp[4] * p[1] + mvp[8] * p[2] + mvp[12];
                let y = mvp[1] * p[0] + mvp[5] * p[1] + mvp[9] * p[2] + mvp[13];
                let w = mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15];
                (w > 0.03).then(|| ([c.x + (x / w + 1.0) / 2.0 * c.w, c.y + (1.0 - y / w) / 2.0 * c.h], w))
            };
            // Pixels par unité de la scène à la profondeur 1
            let px = c.h / (2.0 * (FOV.to_radians() / 2.0).tan());
            for (k, col) in COULEURS_AXES.iter().enumerate() {
                let pt = |t: f64| -> [f32; 3] { std::array::from_fn(|i| o[i] + if i == k { t as f32 } else { 0.0 }) };
                let mut segment = |a: f64, b: f64, epais: f32, coul: Color| {
                    let n = 24;
                    for s in 0..n {
                        let (t0, t1) = (a + (b - a) * s as f64 / n as f64, a + (b - a) * (s + 1) as f64 / n as f64);
                        if let (Some((p0, _)), Some((p1, _))) = (proj(pt(t0)), proj(pt(t1))) {
                            cx.dl.line(p0, p1, epais, coul);
                        }
                    }
                };
                segment(0.0, -0.55 * l, 1.2 * dp, avec_alpha(*col, 0.3));
                segment(0.0, l, 2.0 * dp, *col);
                // La pointe : un chevron dans la direction de l'axe à l'écran
                if let (Some((bout, _)), Some((avant, _))) = (proj(pt(l)), proj(pt(0.97 * l))) {
                    let (dx, dy) = (bout[0] - avant[0], bout[1] - avant[1]);
                    let n = (dx * dx + dy * dy).sqrt();
                    if n > 0.01 {
                        let (ux, uy) = (dx / n, dy / n);
                        let (a, e) = (10.0 * dp, 5.0 * dp);
                        for sgn in [-1.0, 1.0] {
                            cx.dl.line(bout, [bout[0] - ux * a + sgn * uy * e, bout[1] - uy * a - sgn * ux * e], 2.0 * dp, *col);
                        }
                    }
                }
                // Les graduations, cotées aux entiers
                let n = (l / pas).floor() as i64;
                for i in -n..=n {
                    let t = i as f64 * pas;
                    if i == 0 || t < -0.55 * l {
                        continue;
                    }
                    let Some((q, w)) = proj(pt(t)) else { continue };
                    let r = ((pas * taille) as f32 * px / w).clamp(1.2 * dp, 9.0 * dp);
                    let coul = avec_alpha(*col, if t > 0.0 { 0.85 } else { 0.3 });
                    cx.dl.rrect(Rect::new(q[0] - r, q[1] - r, 2.0 * r, 2.0 * r), r, coul);
                    if (t - t.round()).abs() < 1e-9 && t > 0.0 {
                        cx.text_at(q[0] + r + 3.0 * dp, q[1] - 7.0 * dp, &fr(t), 11.5, *col);
                    }
                }
            }
            if let Some((q, _)) = proj(o) {
                let r = 3.5 * dp;
                cx.dl.rrect(Rect::new(q[0] - r, q[1] - r, 2.0 * r, 2.0 * r), r, avec_alpha(couleurs.texte, 0.55));
            }
            // L'origine du fichier, si elle diffère : une croix grise
            if let Some(x) = fichier.filter(|x| (0..3).any(|i| (x[i] - o[i]).abs() > 1e-4)) {
                if let Some((q, _)) = proj(x) {
                    let (e, coul) = (7.0 * dp, avec_alpha(couleurs.texte, 0.45));
                    cx.dl.line([q[0] - e, q[1] - e], [q[0] + e, q[1] + e], 1.5 * dp, coul);
                    cx.dl.line([q[0] - e, q[1] + e], [q[0] + e, q[1] - e], 1.5 * dp, coul);
                    cx.text_at(q[0] + e + 3.0 * dp, q[1] - 7.0 * dp, "fichier", 11.5, coul);
                }
            }
        }
        // Le repère d'orientation, dans le coin bas gauche
        let cote = 64.0 * dp;
        let m = cx.ecart();
        let r = Rect::new(c.x + m, c.bottom() - cote - m, cote, cote);
        let toucher = cx.ui.click(sub_id(REPERE, f as usize), r, None);
        let fond = if cx.ui.pressed(sub_id(REPERE, f as usize)) { couleurs.puce } else { avec_alpha(couleurs.surface, 0.7) };
        cx.dl.rrect(r, 8.0 * dp, fond);
        let (cxm, cym, long) = (r.cx(), r.cy(), cote * 0.3);
        // De l'axe le plus loin au plus proche
        let mut ordre: Vec<usize> = (0..3).collect();
        ordre.sort_by(|&a, &b| view[4 * a + 2].total_cmp(&view[4 * b + 2]));
        for k in ordre {
            let (vx, vy) = (view[4 * k], view[4 * k + 1]);
            let bout = [cxm + vx * long, cym - vy * long];
            let col = if cel.axes { COULEURS_AXES[k] } else { avec_alpha(COULEURS_AXES[k], 0.4) };
            cx.dl.line([cxm, cym], bout, 2.0 * dp, col);
            let nom = ["X", "Y", "Z"][k];
            let lx = cxm + vx * (long + 9.0 * dp) - cx.measure(nom, 11.5) / 2.0;
            cx.text_at(lx, cym - vy * (long + 9.0 * dp), nom, 11.5, col);
        }
        cx.clip(None);
        if toucher {
            self.active = f;
            if let Some(x) = self.cellules.get_mut(&f) {
                x.axes = !x.axes;
            }
        }
    }

    /// Change la couleur de la brique de la copie de travail du verse `vi`.
    /// L'aspect d'une étape (une chose) de la copie de travail du verse `vi`, ou
    /// de toute la brique (`etape` vide) ; `aspect` vide : aucun.
    /// Donne au paramètre `nom` de l'étape `procedure` `etape` du verse `vi` la
    /// valeur `texte`, vérifiée par la procédure de la brique.
    fn valeur_etape(&mut self, vi: usize, etape: &str, nom: &str, texte: &str) -> Result<(), String> {
        let bibliotheque = self.bibliotheque_profils();
        let reseaux = self.bibliotheque_reseaux();
        let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("plus de copie de travail")?;
        let a = e.brique.csg.as_mut().ok_or("pas d'arbre CSG")?;
        let i = a.etapes.iter().position(|x| x.id == etape).ok_or("étape introuvable")?;
        let p = a.procedure(&a.etapes[i].procedure).ok_or("cette étape n'exécute pas de procédure de la brique")?;
        let x = p.parametres.iter().find(|x| x.nom == nom).ok_or(format!("{} n'a pas de paramètre {nom}", p.nom))?;
        let v = crate::procedure::verifier(x, texte)?;
        if x.genre == crate::procedure::Genre::Profil && a.profil(&v).is_none() && !bibliotheque.iter().any(|p| p.id == v) {
            return Err(format!("profil inconnu : {v}"));
        }
        if x.genre == crate::procedure::Genre::Reseau && a.reseau(&v).is_none() && !reseaux.iter().any(|r| r.id == v) {
            return Err(format!("réseau inconnu : {v}"));
        }
        let et = &mut a.etapes[i];
        match et.valeurs.iter_mut().find(|x| x.0 == nom) {
            Some(x) if x.1 == v => return Ok(()),
            Some(x) => x.1 = v,
            None => et.valeurs.push((nom.to_string(), v)),
        }
        a.completer_reseaux(&reseaux);
        a.completer_profils(&bibliotheque);
        e.revision += 1;
        self.abandon = None;
        Ok(())
    }

    fn changer_aspect(&mut self, vi: usize, etape: Option<&str>, aspect: &str) -> Result<(), String> {
        if !aspect.is_empty() && self.catalogue.as_ref().and_then(|c| c.aspect(aspect)).is_none() {
            return Err(format!("aspect inconnu : {aspect}"));
        }
        let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("plus de copie de travail")?;
        let place = match etape {
            Some(id) => &mut e.brique.csg.as_mut().ok_or("pas d'arbre CSG")?.etapes.iter_mut().find(|x| x.id == id).ok_or("étape introuvable")?.aspect,
            None => &mut e.brique.aspect,
        };
        if place.as_str() != aspect {
            *place = aspect.into();
            e.revision += 1;
            self.abandon = None;
        }
        Ok(())
    }

    /// Un aspect, de la bibliothèque, sinon embarqué dans une construction ouverte.
    fn aspect_de(&self, id: &str) -> Option<&crate::modele::Aspect> {
        if id.is_empty() {
            return None;
        }
        self.catalogue.as_ref().and_then(|c| c.aspect(id)).or_else(|| self.verses.iter().flat_map(|v| &v.assemblage.aspects).find(|a| a.id == id))
    }

    /// La teinte d'une brique dans les listes : celle de son aspect, sinon le gris
    /// neutre.
    fn teinte_brique(&self, b: &Brique) -> Color {
        self.aspect_de(&b.aspect).map_or(GRIS_NEUTRE, |a| a.couleur)
    }

    /// La bibliothèque d'aspects, à embarquer dans une construction.
    fn bibliotheque(&self) -> Vec<crate::modele::Aspect> {
        self.catalogue.as_ref().map(|c| c.aspects.clone()).unwrap_or_default()
    }

    /// Crée une brique (un cube 1 × 1 × 1), l'enregistre, et l'ouvre dans la
    /// cellule active, passée en mode Étapes si elle était en Visualisation.
    /// Écrit les fichiers des exemples qui manquent au catalogue, puis le relit.
    fn installer_exemples(&mut self) -> Result<String, String> {
        let d = self.dossier.clone().ok_or("pas de racine du stockage")?;
        let (ecrits, presents) = Stock::new(&d).installer_exemples()?;
        self.rendus.clear();
        self.relire();
        Ok(if ecrits == 0 {
            format!("Exemples : les {presents} fichiers sont déjà là, rien n'est écrit.")
        } else {
            format!("Exemples : {ecrits} fichiers écrits, {presents} déjà là. Le scooter tout-terrain est dans les constructions.")
        })
    }

    fn nouvelle_brique(&mut self) -> Result<String, String> {
        let mut graine = self.graine;
        let a = structure::depart(&mut graine);
        self.graine = graine;
        self.creer_brique("Nouvelle brique", a)
    }

    /// Crée une brique de cet arbre, l'enregistre, et l'ouvre dans la cellule
    /// active (voir `nouvelle_brique`).
    fn creer_brique(&mut self, nom: &str, a: Arbre) -> Result<String, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let ms = maintenant_ms();
        let br = Brique {
            id: format!("br-{}", base36(ms)),
            nom: nom.into(),
            tags: Vec::new(),
            famille: String::new(),
            couleur: [0xB4, 0xB4, 0xB4, 255],
            forme: String::new(),
            slots: Vec::new(),
            csg: Some(a),
            modifiee: stock::date_iso(ms),
            origine: String::new(),
            aspect: String::new(),
        };
        let chemin = Stock::new(dossier).enregistrer_brique(&br)?;
        self.relire();
        self.choisir(Some(br.id.clone()));
        let f = self.active;
        if self.verse_de(f).and_then(|v| v.brique()) != Some(&br.id) {
            return Ok(format!("Créée : {} ({}), {} ; pas ouverte dans la cellule active.", br.nom, br.id, chemin.display()));
        }
        if self.mode(f) == 0 {
            self.surface.changer_mode(f, MODE_ETAPES);
        }
        Ok(format!("Créée : {} ({}), {}", br.nom, br.id, chemin.display()))
    }

    /// Analyse un fichier OBJ de `Briques/import` avec cette échelle et cette
    /// origine ; l'analyse reste pour l'ajout.
    fn analyser_import(&mut self, fichier: &str, echelle: f64, origine: crate::import::Origine) -> Result<String, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let a = crate::import::analyser(&dossier, fichier, echelle, origine);
        let msg = match &a.refus {
            Some(r) => format!("{fichier} refusé : {r}"),
            None => format!("{fichier} (× {}, origine {}) : {}", fr(echelle), origine.nom(), a.lignes.join(" ; ")),
        };
        self.import_analyse = Some(a);
        Ok(msg)
    }

    /// La rubrique d'import du panneau Briques : les fichiers OBJ de
    /// `Briques/import`, le rapport du fichier choisi, son échelle, son origine et
    /// l'ajout.
    fn panneau_import(&self, cx: &mut Cx, b: &mut Body) -> Option<GesteImport> {
        use crate::import::{Origine, ECHELLES};
        let mut g = None;
        let choix = |t: String, oui: bool| if oui { format!("[{t}]") } else { t };
        cx.section(b, "IMPORTER UN MAILLAGE");
        let a = self.import_analyse.as_ref();
        let noms: Vec<String> = self.import_fichiers.iter().map(|f| choix(f.clone(), a.is_some_and(|a| &a.fichier == f))).collect();
        if let Some(i) = cx.choix(b, sub_id(IMPORT, 0), &noms.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            g = Some(GesteImport::Fichier(self.import_fichiers[i].clone()));
        }
        let Some(a) = a else {
            cx.note(b, "Touche un fichier OBJ pour l'analyser.");
            return g;
        };
        for l in &a.lignes {
            cx.note(b, l);
        }
        if let Some(r) = &a.refus {
            cx.note(b, &format!("Refusé : {r}"));
            return g;
        }
        cx.note(b, "Échelle (un OBJ est souvent en millimètres) :");
        let e: Vec<String> = ECHELLES.iter().map(|x| choix(format!("× {}", fr(*x)), *x == a.echelle)).collect();
        if let Some(i) = cx.choix(b, sub_id(IMPORT, 1), &e.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            g = Some(GesteImport::Echelle(ECHELLES[i]));
        }
        cx.note(b, "Origine :");
        let o: Vec<String> = Origine::TOUTES.iter().map(|x| choix(x.nom().into(), *x == a.origine)).collect();
        if let Some(i) = cx.choix(b, sub_id(IMPORT, 2), &o.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            g = Some(GesteImport::Origine(Origine::TOUTES[i]));
        }
        if let Some(i) = cx.liens(b, sub_id(IMPORT, 3), &["Ajouter à la brique", "Nouvelle brique"]) {
            g = Some(GesteImport::Ajouter(i == 1));
        }
        g
    }

    /// Exporte le niveau `n` (en cache) de la brique `id` en OBJ dans le dossier
    /// d'import, où il s'analyse et s'ajoute comme tout fichier.
    fn exporter_lod(&mut self, id: &str, n: usize) -> Result<String, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let b = self.brique_par_id(id).cloned().ok_or("brique introuvable")?;
        let f = crate::import::exporter(&dossier, &b, n)?;
        self.import_fichiers = crate::import::fichiers(&dossier);
        Ok(format!("Exporté : Briques/import/{f}, dans la rubrique d'import (échelle × 1, origine telle quelle pour le garder en place)."))
    }

    /// Le maillage analysé : ajouté à la copie de travail du verse de la cellule
    /// active (uni à sa racine), ou dans une brique neuve.
    fn importer_maillage(&mut self, nouvelle: bool) -> Result<String, String> {
        let a = self.import_analyse.clone().ok_or("aucun fichier analysé")?;
        let Some(mut m) = a.maillage.clone() else {
            return Err(format!("{} est refusé : {}", a.fichier, a.refus.unwrap_or_default()));
        };
        m.id = format!("ma-{}", base36(maintenant_ms()));
        let (nom, n) = (a.nom(), m.triangles.len());
        if nouvelle {
            let mut graine = self.graine;
            let mut arbre = Arbre { racine: String::new(), etapes: Vec::new(), maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() };
            structure::ajouter_maillage(&mut arbre, m, &nom, &mut graine)?;
            self.graine = graine;
            return self.creer_brique(&nom, arbre);
        }
        let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
        if self.verses.get(vi).and_then(|v| v.edition.as_ref()).is_none() {
            return Err("la cellule active n'a pas de copie de travail : ouvre une brique en mode Étapes ou Modeleur, ou choisis « Nouvelle brique »".into());
        }
        self.structurer(vi, |arbre, s| structure::ajouter_maillage(arbre, m, &nom, s).map(Some))?;
        Ok(format!("Maillage « {nom} » ({n} triangles) ajouté à la copie de travail, uni à la racine."))
    }

    /// Met une brique à la corbeille ; les verses qui la montraient se vident.
    /// Refusé si une copie de travail modifiée en dépend.
    fn jeter_brique(&mut self, id: &str) -> Result<String, String> {
        if self.verses.iter().any(|v| v.brique().map(|b| b.as_str()) == Some(id) && v.edition.as_ref().is_some_and(|e| self.modifiee(e))) {
            return Err("cette brique a une copie de travail modifiée : enregistre-la ou abandonne-la d'abord (mode Étapes)".into());
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_brique(id)?;
        // Un assemblage libre de cette seule brique se vide ; les autres gardent
        // leur copie
        for v in &mut self.verses {
            if v.libre() && v.brique().map(|b| b.as_str()) == Some(id) {
                v.assemblage = Arc::new(Construction::default());
                v.edition = None;
            }
        }
        if self.detail.as_deref() == Some(id) {
            self.detail = None;
        }
        self.jeter = None;
        self.relire();
        Ok(format!("Mise à la corbeille : {}", dest.display()))
    }

    /// Met une construction à la corbeille ; les verses qui la montraient se vident.
    /// Renomme la construction `id` du stockage : son fichier est réécrit, comme les
    /// verses qui la montrent.
    fn renommer_construction(&mut self, id: &str, texte: &str) -> Result<String, String> {
        let t = texte.trim();
        if t.is_empty() {
            return Err("le nom de la construction ne peut pas être vide".into());
        }
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        let c = self.catalogue.as_mut().ok_or("pas de catalogue")?;
        if c.constructions.iter().any(|k| k.id != id && k.nom == t) {
            return Err(format!("une autre construction s'appelle déjà « {t} »"));
        }
        let k = c.constructions.iter_mut().find(|k| k.id == id).ok_or("construction introuvable")?;
        if k.nom == t {
            return Ok(format!("La construction s'appelle déjà « {t} »."));
        }
        let mut n = k.clone();
        n.nom = t.into();
        n.modifiee = stock::date_iso(maintenant_ms());
        st.enregistrer_construction(&n)?;
        let ancien = std::mem::replace(k, n);
        for v in self.verses.iter_mut().filter(|v| !v.brouillon && v.assemblage.id == id) {
            Arc::make_mut(&mut v.assemblage).nom = t.into();
        }
        Ok(format!("« {} » renommée « {t} ».", ancien.nom))
    }

    fn jeter_construction(&mut self, id: &str) -> Result<String, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_construction(id)?;
        for v in &mut self.verses {
            if (!v.brouillon && v.assemblage.id == id) || v.a_charger.as_deref() == Some(id) {
                v.assemblage = Arc::new(Construction::default());
                v.a_charger = None;
            }
        }
        self.jeter = None;
        self.relire();
        Ok(format!("Mise à la corbeille : {}", dest.display()))
    }

    /// Change la structure de l'arbre de la copie de travail du verse `vi` ; `f`
    /// renvoie l'étape à choisir ensuite.
    fn structurer(&mut self, vi: usize, f: impl FnOnce(&mut Arbre, &mut u64) -> Result<Option<String>, String>) -> Result<(), String> {
        if !self.valider_saisie() {
            return Err("valeur refusée dans le champ en cours".into());
        }
        self.clavier.fermer();
        let mut graine = self.graine;
        let bibliotheque = self.bibliotheque_profils();
        let reseaux = self.bibliotheque_reseaux();
        let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("plus de copie de travail")?;
        let a = e.brique.csg.as_mut().ok_or("pas d'arbre CSG")?;
        let mut b = a.clone();
        let choisir = f(&mut b, &mut graine)?;
        b.completer_reseaux(&reseaux);
        b.completer_profils(&bibliotheque);
        self.graine = graine;
        e.choisie = choisir.filter(|c| b.etape(c).is_some());
        if b != *a {
            *a = b;
            e.revision += 1;
            self.abandon = None;
        }
        self.structure = None;
        self.avis_modeleur = None;
        Ok(())
    }

    /// Applique un geste de structure à l'étape `id` du verse `vi`, montré par la
    /// cellule `f`.
    fn geste(&mut self, f: CelluleId, vi: usize, id: String, g: Geste) -> Result<(), String> {
        let garder = Some(id.clone());
        match g {
            Geste::Menu(m) => {
                self.structure = m.map(|m| (f, id, m));
                Ok(())
            }
            Geste::Combiner(op, autre) => self.structurer(vi, |a, s| structure::combiner(a, &id, &op, Some(autre), s).map(Some)),
            Geste::Repeter => self.structurer(vi, |a, s| structure::combiner(a, &id, "repeat", None, s).map(Some)),
            Geste::Operation(op) => self.structurer(vi, |a, _| structure::changer_operation(a, &id, &op).map(|_| garder)),
            Geste::Echanger => self.structurer(vi, |a, _| structure::echanger(a, &id).map(|_| garder)),
            Geste::Renvoi(cle, cible) => self.structurer(vi, |a, _| structure::changer_renvoi(a, &id, &cle, &cible).map(|_| garder)),
            Geste::Supprimer => self.structurer(vi, |a, _| structure::supprimer(a, &id)),
            Geste::Dupliquer => self.structurer(vi, |a, s| structure::dupliquer(a, &id, s).map(Some)),
            Geste::Racine => self.structurer(vi, |a, _| structure::prendre_racine(a, &id).map(|_| garder)),
            Geste::Nettoyer => self.structurer(vi, |a, _| {
                structure::nettoyer(a);
                Ok(garder)
            }),
        }
    }

    /// Applique la saisie en cours ; faux (et la saisie reste, en rouge) si la valeur
    /// est refusée.
    fn valider_saisie(&mut self) -> bool {
        let Some(s) = self.saisie.take() else { return true };
        // Un champ touché sans être changé : rien à appliquer (son texte peut
        // arrondir la valeur)
        if let Champ::Nombre(_) | Champ::Vecteur(..) = s.champ {
            let et = self.verses.get(s.verse).and_then(|v| v.edition.as_ref()).and_then(|e| e.brique.csg.as_ref()).and_then(|a| a.etape(&s.etape));
            if et.is_some_and(|et| valeur_champ(et, &s.champ) == s.ed.texte.trim()) {
                return true;
            }
        }
        // Le nom d'une chose, saisi dans son titre (Recette) : il ne touche pas sa
        // forme (voir structure::nommer_chose)
        if s.champ == Champ::Nom && self.ligne_recette.as_ref().is_some_and(|l| l.verse == s.verse && l.etape == s.etape && l.partie == recette::Partie::Titre) {
            let (vi, id, texte) = (s.verse, s.etape.clone(), s.ed.texte.clone());
            let mut chose = id.clone();
            let fait = self.structurer(vi, |a, gr| {
                chose = structure::nommer_chose(a, &id, &texte, gr)?;
                Ok(Some(chose.clone()))
            });
            return match fait {
                Ok(()) => {
                    if let Some(l) = self.ligne_recette.as_mut() {
                        l.etape = chose;
                    }
                    true
                }
                Err(x) => {
                    self.avis_modeleur = Some(x);
                    self.saisie = Some(Saisie { erreur: true, ..s });
                    false
                }
            };
        }
        match self.modifier(s.verse, &s.etape, &s.champ, &s.ed.texte) {
            Ok(()) => true,
            Err(x) => {
                if let Champ::NomMeca | Champ::Ddl(..) = s.champ {
                    self.avis_meca = Some(x);
                } else if let Champ::Aspect(_) = s.champ {
                    self.avis_aspects = Some(x);
                } else if let Champ::Procedure(_) = s.champ {
                    self.avis_procedures = Some(x);
                } else if let Champ::NomProfil | Champ::PointProfil(_) | Champ::ControleProfil(..) | Champ::Calage | Champ::FormeProfil(_) | Champ::InsertionProfil = s.champ {
                    self.avis_profils = Some(x);
                } else if let Champ::NomReseau | Champ::NomSommet | Champ::PositionSommet(_) | Champ::Cintrage | Champ::SectionPosition(_) | Champ::SectionEchelle(_) | Champ::SectionRotation(_) | Champ::CalageReseau = s.champ {
                    self.avis_reseaux = Some(x);
                } else if let Champ::NomMaille | Champ::PlanMaille = s.champ {
                    self.avis_maillages = Some(x);
                } else if s.champ == Champ::NomConstruction {
                    self.avis_catalogue = Some(x);
                } else if s.champ == Champ::NomAssemblage {
                    self.avis_assemblage = Some(x);
                } else {
                    self.avis_modeleur = Some(x);
                }
                self.saisie = Some(Saisie { erreur: true, ..s });
                false
            }
        }
    }

    /// Enregistre la copie de travail du verse `vi` dans le catalogue : comme une
    /// nouvelle brique (`copie`), ou sur elle-même.
    fn enregistrer(&mut self, vi: usize, copie: bool) -> Result<String, String> {
        if !self.valider_saisie() {
            return Err("valeur refusée dans le champ en cours".into());
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail")?;
        let mut br = e.brique.clone();
        let ms = maintenant_ms();
        if copie {
            br.origine = br.id.clone();
            br.id = format!("br-{}", base36(ms));
            br.nom = format!("{} (copie)", br.nom);
        }
        br.modifiee = stock::date_iso(ms);
        let chemin = Stock::new(dossier).enregistrer_brique(&br)?;
        let mut msg = format!("Enregistrée : {} ({}), {}", br.nom, br.id, chemin.display());
        // Des slots dont le type n'est pas dans la méca enregistrée (5.90)
        let manquants = self.types_non_enregistres(&br);
        if !manquants.is_empty() {
            let (copie, inconnus): (Vec<_>, Vec<_>) = manquants.into_iter().partition(|x| x.1);
            if !copie.is_empty() {
                msg += &format!("\nAttention : type{} {} pas encore enregistré{} dans Méca : Enregistrer dans le panneau Méca, sinon les slots perdront leur liaison.", if copie.len() > 1 { "s" } else { "" }, copie.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "), if copie.len() > 1 { "s" } else { "" });
            }
            if !inconnus.is_empty() {
                msg += &format!("\nAttention : type{} inconnu{} de la méca : {} (aucune liaison possible).", if inconnus.len() > 1 { "s" } else { "" }, if inconnus.len() > 1 { "s" } else { "" }, inconnus.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "));
            }
        }
        let (choisie, slot) = (e.choisie.clone(), e.slot.clone());
        let uid = self.prochaine_edition;
        self.prochaine_edition += 1;
        let id = br.id.clone();
        self.abandon = None;
        self.relire();
        // Une copie enregistrée à part devient la brique du verse
        if self.verses[vi].brique() != Some(&id) {
            self.verses[vi].edition = None;
            self.mettre_brique(vi, Some(id))?;
        }
        self.verses[vi].edition = Some(Copie { uid, revision: 0, brique: br, choisie, slot, ecart: Default::default() });
        Ok(msg)
    }

    /// La clé de rendu `k` si son rendu est prêt ; sinon, pour le modeleur, celle de
    /// la plus récente révision déjà calculée (on la montre en attendant).
    fn cle_prete(&self, k: String) -> String {
        if self.rendus.contains_key(&k) {
            return k;
        }
        let Some((uid, rev, suite)) = cle_edition(&k) else { return k };
        self.rendus.keys().filter_map(|x| cle_edition(x).filter(|c| c.0 == uid && c.2 == suite && c.1 < rev).map(|c| (c.1, x))).max().map_or(k.clone(), |x| x.1.clone())
    }

    /// Si la cellule `f` montre de la 3D : pas dans les modes en liste, ni dans les
    /// modes Modeleur et Slots sans copie de travail (sans arbre CSG pour le
    /// Modeleur).
    fn en_3d(&self, f: CelluleId) -> bool {
        match self.mode(f) {
            MODE_ETAPES | MODE_LISTE_SLOTS | MODE_GRAPHE | MODE_RECETTE | MODE_NOMENCLATURE | MODE_PROCEDURES | MODE_PROFIL => false,
            MODE_MODELEUR => self.verse_de(f).and_then(|v| v.edition.as_ref()).is_some_and(|e| e.brique.csg.is_some()),
            MODE_SLOTS => self.verse_de(f).is_some_and(|v| v.edition.is_some()),
            _ => true,
        }
    }

    /// Le mode Nomenclature : les briques du verse de la cellule `f` par référence
    /// (quantité, tags, id), puis le total des slots par type et le volume.
    fn contenu_nomenclature(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let Some(vi) = self.cellules.get(&f).map(|c| c.verse) else { return };
        // Sommets et faces de chaque niveau de détail (3.30.1), toutes instances
        // comptées, d'après l'en-tête des fichiers du cache ; rien pour un niveau
        // dont une brique n'est pas encore calculée
        let lods: Vec<Option<(usize, usize)>> = {
            let (mut empreintes, mut entetes) = (std::mem::take(&mut self.empreintes), std::mem::take(&mut self.lod_entetes));
            let l = match (self.verses.get(vi), &self.dossier) {
                (Some(v), Some(dossier)) => {
                    let k = &v.assemblage;
                    let mut poses: Vec<(&Brique, usize)> = Vec::new();
                    let mut manque = false;
                    for i in &k.instances {
                        if let Some(x) = poses.iter_mut().find(|x| x.0.id == i.brique) {
                            x.1 += 1;
                        } else if let Some(b) = k.briques.iter().find(|b| b.id == i.brique) {
                            poses.push((b, 1));
                        } else {
                            manque = true;
                        }
                    }
                    (0..csg::NIVEAUX)
                        .map(|n| {
                            if manque || poses.is_empty() {
                                return None;
                            }
                            poses.iter().try_fold((0, 0), |(s, t), (b, q)| {
                                let e = empreintes.entry((cle(b), n)).or_insert_with(|| crate::lod::empreinte(b, n)).clone();
                                let chemin = crate::lod::chemin(dossier, &b.id, n);
                                let (tri, d) = entetes.entry((b.id.clone(), n, e.clone())).or_insert_with(|| crate::lod::entete(&chemin, &e)).clone()?;
                                Some((s + d?.sommets * q, t + tri * q))
                            })
                        })
                        .collect()
                }
                _ => Vec::new(),
            };
            (self.empreintes, self.lod_entetes) = (empreintes, entetes);
            l
        };
        let Some(v) = self.verses.get(vi) else { return };
        let k = &v.assemblage;
        let titre = format!("NOMENCLATURE · {}", if k.nom.is_empty() { &v.nom } else { &k.nom }.to_uppercase());
        // Les références : (brique, quantité), la plus posée d'abord
        let mut refs: Vec<(String, usize)> = Vec::new();
        for i in &k.instances {
            match refs.iter_mut().find(|x| x.0 == i.brique) {
                Some(x) => x.1 += 1,
                None => refs.push((i.brique.clone(), 1)),
            }
        }
        let brique = |id: &str| k.briques.iter().find(|b| b.id == id);
        let nom = |id: &str| brique(id).map_or(id.to_string(), |b| b.nom.clone());
        refs.sort_by(|a, b| b.1.cmp(&a.1).then(nom(&a.0).cmp(&nom(&b.0))));
        let nature = if v.a_charger.is_some() {
            "construction pas encore chargée".to_string()
        } else if v.libre() {
            "assemblage libre".into()
        } else if v.brouillon {
            format!("construction {} en cours de modification", v.origine.as_deref().unwrap_or(&k.id))
        } else {
            format!("construction {}", k.id)
        };
        let resume = format!("{nature} · {} · {} référence{}", briques(k.instances.len(), false), refs.len(), if refs.len() > 1 { "s" } else { "" });
        // Chaque ligne : (nom, couleur, quantité, détail)
        let lignes: Vec<(String, Option<Color>, usize, String)> = refs
            .iter()
            .map(|(id, n)| {
                let b = brique(id);
                let mut d: Vec<&str> = b.map_or(Vec::new(), |b| b.tags.iter().map(|x| x.as_str()).collect());
                d.push(id);
                let sans = if b.is_some_and(|b| b.csg.is_none()) { " · sans CSG" } else { "" };
                (nom(id), b.map(|b| self.teinte_brique(b)), *n, format!("{}{sans}", d.join(" · ")))
            })
            .collect();
        // Les slots par type, et le volume si tous les rendus sont là
        let mut types: Vec<(String, usize)> = Vec::new();
        let mut volume = Some(0.0);
        for (id, n) in &refs {
            let Some(b) = brique(id) else {
                volume = None;
                continue;
            };
            for sl in &b.slots {
                match types.iter_mut().find(|t| t.0 == sl.type_id) {
                    Some(t) => t.1 += sl.compte() * n,
                    None => types.push((sl.type_id.clone(), sl.compte() * n)),
                }
            }
            // Une brique ouverte (une surface sans volume, 5.40) compte pour rien
            let vol = self.rendus.get(&cle(b)).and_then(|r| match &r.diagnostic {
                Some(d) => Some(d.volume * *n as f64),
                None if r.maillage.is_some() && !r.diagnostics_en_cours => Some(0.0),
                None => None,
            });
            volume = volume.zip(vol).map(|(a, x)| a + x);
        }
        types.sort_by(|a, b| b.1.cmp(&a.1));
        let nom_type = |t: &str| self.catalogue.as_ref().map_or(t.to_string(), |c| c.nom_type(t).to_string());
        let slots = types.iter().map(|(t, n)| format!("{n} × {}", nom_type(t))).collect::<Vec<_>>().join(", ");
        // Les copies qui diffèrent du catalogue (3.30)
        let differentes = self.copies_differentes(vi);
        let a_jour = differentes.iter().filter(|d| d.2.is_empty()).count();
        let avis = self.avis_nomenclature.as_ref().filter(|a| a.0 == vi && a.1 == k.modifiee).map(|a| a.2.clone());
        let mut maj: Option<Option<String>> = None;
        let mut b = cx.body(sub_id(NOMENCLATURE, f as usize), r, &self.scrolls);
        cx.section(&mut b, &titre);
        cx.note(&mut b, &resume);
        if !k.instances.is_empty() {
            for (n, x) in lods.iter().enumerate() {
                cx.note(&mut b, &match x {
                    Some((s, t)) => format!("Niveau {n} : {} sommets · {} faces", milliers(*s), milliers(*t)),
                    None => format!("Niveau {n} : en attente du calcul"),
                });
            }
        }
        if let Some(a) = &avis {
            for l in a.lines() {
                cx.note(&mut b, l);
            }
        }
        if a_jour > 1 && cx.liens_serres(&mut b, sub_id(LIGNES_NOMENCLATURE, f as usize * 1000 + 999), &["Tout mettre à jour"]).is_some() {
            maj = Some(None);
        }
        if lignes.is_empty() {
            cx.note(&mut b, "Aucune brique posée : choisis-en une dans le panneau Briques, ou assemble-en dans une cellule Assembleur.");
        }
        for (j, (nom, couleur, n, detail)) in lignes.iter().enumerate() {
            cx.row_info(&mut b, sub_id(LIGNES_NOMENCLATURE, f as usize * 1000 + j), nom, *couleur, &format!("× {n}"), false);
            cx.note(&mut b, detail);
            if let Some((id, _, raisons)) = refs.get(j).and_then(|(id, _)| differentes.iter().find(|d| &d.0 == id)) {
                cx.note(&mut b, "Le catalogue en a une autre version.");
                if raisons.is_empty() {
                    if cx.liens_serres(&mut b, sub_id(LIGNES_NOMENCLATURE, f as usize * 1000 + 500 + j), &["Mettre à jour"]).is_some() {
                        maj = Some(Some(id.clone()));
                    }
                } else {
                    cx.note(&mut b, &format!("Pas de mise à jour : {}.", raisons.join(", ")));
                }
            }
        }
        if !lignes.is_empty() {
            cx.note(&mut b, &format!("Slots : {}", if slots.is_empty() { "aucun".into() } else { slots }));
            cx.note(&mut b, &match volume {
                Some(x) => format!("Volume total : {}", format!("{x:.4}").replace('.', ",")),
                None => "Volume total : en attente des rendus".into(),
            });
        }
        cx.body_end(b, &mut self.scrolls);
        if let Some(q) = maj {
            self.active = f;
            let r = self.mettre_a_jour_copies(vi, q.as_deref());
            let date = self.verses.get(vi).map(|v| v.assemblage.modifiee.clone()).unwrap_or_default();
            self.avis_nomenclature = Some((vi, date, r.unwrap_or_else(|e| e)));
        }
    }

    /// Ce que montre une cellule du modeleur sans 3D : la liste des étapes (mode
    /// Étapes), ou pourquoi il n'y a rien à modeler.
    fn contenu_modeleur(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let Some(vi) = self.cellules.get(&f).map(|c| c.verse) else { return };
        let mut b = cx.body(sub_id(ETAPES, f as usize), r, &self.scrolls);
        let v = &self.verses[vi];
        let Some(e) = &v.edition else {
            cx.section(&mut b, "MODELEUR");
            let n = v.instances().len();
            let pourquoi = if n > 1 {
                format!("Ce verse contient {n} briques : le modeleur travaille sur un verse d'une seule brique.")
            } else if v.brique().is_some() {
                "Cette brique n'a pas d'arbre CSG : rien à modeler.".into()
            } else {
                "Le modeleur travaille sur un verse d'une seule brique : choisis-en une dans le panneau Briques.".into()
            };
            cx.note(&mut b, &pourquoi);
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        let Some(a) = &e.brique.csg else {
            cx.section(&mut b, "MODELEUR");
            cx.note(&mut b, "Cette brique n'a pas d'arbre CSG : rien à modeler.");
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        let cle_rendu = self.cle_prete(e.cle());
        let a_jour = cle_rendu == e.cle();
        let rendu = self.rendus.get(&cle_rendu);
        cx.section(&mut b, &format!("ÉTAPES · {}", e.brique.nom.to_uppercase()));
        let etat = if !self.modifiee(e) { "copie de travail, non modifiée".to_string() } else { format!("copie de travail, {} modifications", e.revision) };
        let origine = if e.brique.origine.is_empty() { String::new() } else { format!(" · copie de {}", e.brique.origine) };
        cx.note(&mut b, &format!("{} · {etat}{origine}", e.brique.id));
        let attente = if a_jour { "" } else { " (recalcul en cours)" };
        cx.note(&mut b, &match rendu {
            Some(r) => match &r.diagnostic {
                Some(d) => format!("Brique{attente} : {} ; {}", r.resume(), d.resume()),
                None => format!("Brique{attente} : {}", r.resume()),
            },
            None => "Brique : calcul en cours…".into(),
        });
        // Enregistrer, abandonner
        let action = liens_copie(cx, &mut b, sub_id(ACTIONS, f as usize), e, self.abandon, self.modifiee(e));
        if let Some(x) = &self.avis_modeleur {
            cx.note(&mut b, x);
        }
        let mut nouvelle: Option<Saisie> = None;
        // Le nom et l'aspect de la brique
        // Un aspect choisi : (étape, sinon la brique ; aspect, vide pour aucun)
        let mut aspect_choisi: Option<(Option<String>, String)> = None;
        // Un tag proposé, touché pour l'ajouter à la brique ; la liste repliée ou dépliée
        let mut tag_ajoute: Option<String> = None;
        let mut basculer_proposes = false;
        // Une famille proposée, touchée ; la liste repliée ou dépliée (7.40)
        let famille_choisie: Option<String>;
        let basculer_familles: bool;
        let aspects: Vec<(String, String)> = self.catalogue.as_ref().map(|c| c.aspects.iter().map(|a| (a.id.clone(), a.nom.clone())).collect()).unwrap_or_default();
        // Les choix « aucun · brut de fonte · … », celui en place en accent
        let liens_aspects = |actuel: &str| -> Vec<String> {
            std::iter::once(("".to_string(), "aucun".to_string())).chain(aspects.iter().cloned()).map(|(id, nom)| if id == actuel { format!("[{nom}]") } else { nom }).collect()
        };
        {
            let (dp, pale) = (cx.dp, cx.couleurs().pale);
            let h = (cx.commande() * 0.8).round();
            let xl = b.x + 70.0 * dp;
            let y = b.y + 6.0 * dp;
            cx.text_at(b.x, y + h / 2.0, "brique", 13.5, pale);
            let r = Rect::new(xl, y, b.x + b.w - xl, h);
            let cle = sub_id(NOM_BRIQUE, f as usize);
            match self.saisie.as_mut().filter(|s| s.cle == cle) {
                Some(s) => clavier::champ_dans(cx, &b, r, cle, "", &mut s.ed, &mut self.clavier, s.erreur, false),
                None => {
                    let mut ed = Edition::new(&e.brique.nom);
                    clavier::champ_dans(cx, &b, r, cle, "", &mut ed, &mut self.clavier, false, false);
                    if self.clavier.cible == Some(cle) && self.saisie.as_ref().map_or(true, |s| s.cle != cle) {
                        nouvelle = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::NomBrique, ed, erreur: false });
                    }
                }
            }
            b.y = y + h + 4.0 * dp;
            // Les tags (4.60) : un champ, séparés par des virgules
            let y = b.y;
            cx.text_at(b.x, y + h / 2.0, "tags", 13.5, pale);
            let r = Rect::new(xl, y, b.x + b.w - xl, h);
            let cle = sub_id(TAGS_BRIQUE, f as usize);
            match self.saisie.as_mut().filter(|s| s.cle == cle) {
                Some(s) => clavier::champ_dans(cx, &b, r, cle, "aucun, séparés par des virgules", &mut s.ed, &mut self.clavier, s.erreur, false),
                None => {
                    let mut ed = Edition::new(&e.brique.tags.join(", "));
                    clavier::champ_dans(cx, &b, r, cle, "aucun, séparés par des virgules", &mut ed, &mut self.clavier, false, false);
                    if self.clavier.cible == Some(cle) && self.saisie.as_ref().map_or(true, |s| s.cle != cle) {
                        nouvelle = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::TagsBrique, ed, erreur: false });
                    }
                }
            }
            b.y = y + h + 4.0 * dp;
            // Les tags des autres briques, que celle-ci n'a pas : un lien les ajoute
            let proposes = self.tags_proposes(&e.brique.tags);
            if !proposes.is_empty() {
                // Repliables (4.70)
                if cx.note_depliable(&mut b, sub_id(TAGS_REPLI, f as usize), self.proposes_ouverts, "tags proposés", &format!(" · {}", proposes.len()), false, &[]) {
                    basculer_proposes = true;
                }
                if self.proposes_ouverts {
                    let l: Vec<String> = proposes.iter().map(|t| format!("+ {t}")).collect();
                    if let Some(k) = cx.liens_serres(&mut b, sub_id(TAGS_PROPOSES, f as usize), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                        tag_ajoute = Some(proposes[k].clone());
                    }
                }
            }
            // La famille (7.40)
            let fp = self.familles_proposees(&e.brique.famille);
            let (n, bascule, choisie) = champ_famille(cx, &mut b, &mut self.saisie, &mut self.clavier, f, vi, &e.brique.famille, &fp, self.familles_ouvertes);
            nouvelle = nouvelle.or(n);
            basculer_familles = bascule;
            famille_choisie = choisie;
            if !aspects.is_empty() {
                cx.note(&mut b, "Aspect de la brique (ses faces sans aspect propre) :");
                let l = liens_aspects(&e.brique.aspect);
                if let Some(k) = cx.choix(&mut b, sub_id(ASPECT_BRIQUE, f as usize), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    aspect_choisi = Some((None, if k == 0 { String::new() } else { aspects[k - 1].0.clone() }));
                }
            }
        }
        let infos: HashMap<&str, &InfoEtape> = rendu.map(|r| r.par_etape.iter().map(|x| (x.id.as_str(), x)).collect()).unwrap_or_default();
        let mut choix = None;
        let mut hors = false;
        let amener = self.vu.get(&f) != Some(&(e.uid, e.choisie.clone()));
        let mut geste: Option<Geste> = None;
        let mut bloc: Option<(f32, f32)> = None;
        for (rang, g) in rangees(a).into_iter().enumerate() {
            let et = &a.etapes[g.i];
            if g.hors && !hors {
                hors = true;
                cx.section(&mut b, "HORS DE L'ARBRE");
                if cx.liens(&mut b, sub_id(STRUCT, f as usize * 16 + 6), &["Retirer les étapes hors de l'arbre"]).is_some() {
                    geste = Some(Geste::Nettoyer);
                }
            }
            let est = e.choisie.as_deref() == Some(et.id.as_str());
            let info = infos.get(et.id.as_str());
            let defaut = info.is_some_and(|x| x.diagnostic.anomalies() > 0);
            let mut details = Vec::new();
            if g.deja {
                details.push(("déjà listée plus haut".to_string(), false));
            } else {
                if let Some((lo, hi)) = info.and_then(|x| x.boite) {
                    details.push((texte_boite(lo, hi), false));
                } else if g.hors {
                    details.push(("pas calculée".to_string(), false));
                } else if let Some(n) = rendu.and_then(|r| r.ouvertes.get(et.id.as_str())).filter(|_| a_jour) {
                    // Sans volume, mais une surface ouverte (5.40.1)
                    details.push((format!("surface ouverte ({n} triangles)"), false));
                } else if rendu.is_some_and(|r| !r.diagnostics_en_cours) && a_jour {
                    // Toute étape de l'arbre est calculée : sans volume, elle est vide
                    details.push(("vide : aucun volume".to_string(), true));
                }
                if let Some((lo, hi)) = info.and_then(|x| x.boite_brique) {
                    details.push((format!("dans la brique : {}", texte_boite(lo, hi)), false));
                }
                let t = transformations(et);
                if !t.is_empty() {
                    details.push((t, false));
                }
                if let Some(t) = info.and_then(|x| x.texte_communes()) {
                    details.push((t, defaut));
                }
            }
            if est {
                let masquee = if et.visible { "" } else { " · masquée" };
                details.push((format!("{} · {}{masquee}", et.id, genre_fr(&et.genre)), false));
                if !et.nombres.is_empty() {
                    details.push((et.nombres.iter().map(|(k, x)| format!("{k} = {}", fr(*x))).collect::<Vec<_>>().join(", "), false));
                }
                if !et.renvois.is_empty() {
                    details.push((et.renvois.iter().map(|(k, x)| format!("{k} : {}", nom_etape(a, x))).collect::<Vec<_>>().join(", "), false));
                }
                if et.renvois.is_empty() {
                    details.push(("Primitive centrée sur l'origine.".to_string(), false));
                }
                if et.translation != [0.0; 3] && et.rotation != [0.0; 3] {
                    details.push(("Déplacée, puis tournée autour de l'origine (ordre de rBang) : la rotation déplace aussi.".to_string(), false));
                }
                if let Some(p) = &g.transforme_par {
                    details.push((format!("Un parent la transforme aussi : {p}. La première boîte est celle que reçoit son parent, la seconde sa place dans la brique."), false));
                }
                match (info, g.hors) {
                    (Some(x), _) => details.push((x.diagnostic.resume(), defaut)),
                    (None, false) if rendu.is_none_or(|r| r.diagnostics_en_cours) => details.push(("Diagnostic : calcul en cours…".to_string(), false)),
                    _ => {}
                }
            }
            let l = LigneArbre {
                niveau: g.niveau,
                guides: g.guides.clone(),
                dernier: g.dernier,
                enfants: g.enfants,
                role: g.role.clone(),
                nom: if et.nom.is_empty() { et.id.clone() } else { et.nom.clone() },
                resume: resume_etape(a, et),
                defaut,
                choisie: est,
                details,
            };
            let y_ligne = b.y;
            if cx.ligne_arbre(&mut b, sub_id(LIGNES_ETAPES, f as usize * 10_000 + rang), &l) {
                choix = Some(if est { None } else { Some(et.id.clone()) });
            }
            if !est {
                continue;
            }
            // Les champs de l'étape choisie : nom, paramètres, déplacer, tourner,
            // échelle
            let (dp, pale) = (cx.dp, cx.couleurs().pale);
            // Retrait fixe, quel que soit le niveau de l'étape : les cases gardent
            // leur largeur au fond de l'arbre. Si trois cases ne tiennent pas à
            // côté du libellé, le libellé passe au-dessus.
            let x0 = b.x + 8.0 * dp;
            let h = (cx.commande() * 0.8).round();
            let ecart = 6.0 * dp;
            let larg = |xl: f32, k: f32| (b.x + b.w - xl - ecart * (k - 1.0)) / k;
            let dessus = larg(x0 + 70.0 * dp, 3.0) < 64.0 * dp;
            for (n, (libelle, champs)) in lignes_champs(et).into_iter().enumerate() {
                let k = champs.len() as f32;
                let xl = if dessus && k > 1.0 { x0 } else { x0 + 70.0 * dp };
                if dessus && k > 1.0 {
                    cx.text_at(x0, b.y + 10.0 * dp, &libelle, 13.5, pale);
                    b.y += 20.0 * dp;
                }
                let y = b.y + 3.0 * dp;
                if !(dessus && k > 1.0) {
                    cx.text_at(x0, y + h / 2.0, &libelle, 13.5, pale);
                }
                let w = larg(xl, k).max(30.0 * dp);
                for (j, ch) in champs.into_iter().enumerate() {
                    let cle = sub_id(CHAMPS, (f as usize * 100 + n) * 4 + j);
                    let r = Rect::new(xl + j as f32 * (w + ecart), y, w, h);
                    let num = ch != Champ::Nom;
                    match self.saisie.as_mut().filter(|s| s.cle == cle && s.etape == et.id) {
                        Some(s) => clavier::champ_dans(cx, &b, r, cle, "", &mut s.ed, &mut self.clavier, s.erreur, num),
                        None => {
                            let mut ed = Edition::new(&valeur_champ(et, &ch));
                            clavier::champ_dans(cx, &b, r, cle, "", &mut ed, &mut self.clavier, false, num);
                            if self.clavier.cible == Some(cle) && self.saisie.as_ref().map_or(true, |s| s.cle != cle || s.etape != et.id) {
                                nouvelle = Some(Saisie { cle, verse: vi, etape: et.id.clone(), champ: ch, ed, erreur: false });
                            }
                        }
                    }
                }
                b.y += h + ecart;
            }
            // L'aspect d'une chose (une primitive)
            if !aspects.is_empty() && (structure::PRIMITIVES.contains(&et.genre.as_str()) || et.genre == "maillage" || et.genre == "procedure") {
                cx.note(&mut b, "Aspect (une soustraction imprime celui de son outil) :");
                let l = liens_aspects(&et.aspect);
                if let Some(k) = cx.choix(&mut b, sub_id(ASPECT_ETAPE, f as usize), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    aspect_choisi = Some((Some(et.id.clone()), if k == 0 { String::new() } else { aspects[k - 1].0.clone() }));
                }
            }
            b.y += 8.0 * dp;
            bloc = Some((y_ligne, b.y));
            // La rubrique Structure de l'étape choisie
            let menu = self.structure.as_ref().filter(|(c, i, _)| *c == f && *i == et.id).map(|x| x.2.clone());
            let nom = if et.nom.is_empty() { et.id.clone() } else { et.nom.clone() };
            let booleen = structure::BOOLEENS.contains(&et.genre.as_str());
            let sid = |k: usize| sub_id(STRUCT, f as usize * 16 + k);
            match &menu {
                None => {
                    let mut l = vec!["Combiner", "Dupliquer"];
                    if a.racine != et.id {
                        l.extend(["Supprimer", "Prendre pour racine"]);
                    }
                    match cx.liens(&mut b, sid(0), &l).map(|i| l[i]) {
                        Some("Combiner") => geste = Some(Geste::Menu(Some(Menu::Combiner))),
                        Some("Dupliquer") => geste = Some(Geste::Dupliquer),
                        Some("Supprimer") => geste = Some(Geste::Menu(Some(Menu::Supprimer))),
                        Some(_) => geste = Some(Geste::Racine),
                        None => {}
                    }
                    let mut l2: Vec<(String, Geste)> = Vec::new();
                    if booleen {
                        for op in structure::BOOLEENS.iter().filter(|op| **op != et.genre) {
                            l2.push((format!("En {}", genre_fr(op)), Geste::Operation(op.to_string())));
                        }
                        l2.push(("Échanger a et b".into(), Geste::Echanger));
                    }
                    let cles: &[&str] = if booleen { &["a", "b"] } else if et.genre == "repeat" { &["src"] } else { &[] };
                    for k in cles {
                        l2.push((format!("Changer {k}"), Geste::Menu(Some(Menu::Renvoi(k.to_string())))));
                    }
                    if !l2.is_empty() {
                        let r: Vec<&str> = l2.iter().map(|x| x.0.as_str()).collect();
                        if let Some(i) = cx.liens(&mut b, sid(1), &r) {
                            geste = Some(l2.swap_remove(i).1);
                        }
                    }
                }
                Some(Menu::Combiner) => {
                    cx.note(&mut b, &format!("Envelopper « {nom} » dans :"));
                    match cx.liens(&mut b, sid(2), &["Union", "Soustraction", "Intersection", "Exclusion", "Répétition", "Fermer"]) {
                        Some(i) if i < 4 => geste = Some(Geste::Menu(Some(Menu::Operande(structure::BOOLEENS[i].into())))),
                        Some(4) => geste = Some(Geste::Repeter),
                        Some(_) => geste = Some(Geste::Menu(None)),
                        None => {}
                    }
                }
                Some(Menu::Operande(op)) => {
                    cx.note(&mut b, &format!("{} : « {nom} » en a, et en b :", genre_fr(op)));
                    let mut l: Vec<&str> = structure::PRIMITIVES.iter().map(|g| structure::libelle(g)).collect();
                    l.extend(["Une étape existante", "Fermer"]);
                    let n = structure::PRIMITIVES.len();
                    match cx.liens(&mut b, sid(3), &l) {
                        Some(i) if i < n => geste = Some(Geste::Combiner(op.clone(), Autre::Primitive(structure::PRIMITIVES[i].into()))),
                        Some(i) if i == n => geste = Some(Geste::Menu(Some(Menu::Existante(op.clone())))),
                        Some(_) => geste = Some(Geste::Menu(None)),
                        None => {}
                    }
                }
                Some(Menu::Existante(op)) | Some(Menu::Renvoi(op)) => {
                    let renvoi = matches!(menu, Some(Menu::Renvoi(_)));
                    let possibles = structure::cibles_possibles(a, &et.id);
                    cx.note(&mut b, &if renvoi { format!("{op} de « {nom} » renvoie vers :") } else { format!("{} : « {nom} » en a, et en b l'étape :", genre_fr(op)) });
                    let cibles: Vec<(String, String)> = rangees(a)
                        .iter()
                        .enumerate()
                        .filter(|(_, g)| !g.deja && possibles.contains(&a.etapes[g.i].id))
                        .map(|(n, g)| (format!("{}.\u{a0}{}", n + 1, nom_etape(a, &a.etapes[g.i].id)), a.etapes[g.i].id.clone()))
                        .collect();
                    let mut l: Vec<&str> = cibles.iter().map(|x| x.0.as_str()).collect();
                    l.push("Fermer");
                    if let Some(i) = cx.liens(&mut b, sid(4), &l) {
                        geste = Some(match cibles.get(i) {
                            None => Geste::Menu(None),
                            Some((_, c)) if renvoi => Geste::Renvoi(op.clone(), c.clone()),
                            Some((_, c)) => Geste::Combiner(op.clone(), Autre::Etape(c.clone())),
                        });
                    }
                }
                Some(Menu::Supprimer) => match structure::a_supprimer(a, &et.id) {
                    Ok(l) => {
                        let noms: Vec<String> = l.iter().map(|x| nom_etape(a, x)).collect();
                        let combien = if l.len() == 1 { "1 étape".to_string() } else { format!("{} étapes", l.len()) };
                        cx.note(&mut b, &format!("Supprimer enlève {combien} : {}.", noms.join(", ")));
                        match cx.liens(&mut b, sid(5), &["Confirmer la suppression", "Fermer"]) {
                            Some(0) => geste = Some(Geste::Supprimer),
                            Some(_) => geste = Some(Geste::Menu(None)),
                            None => {}
                        }
                    }
                    Err(x) => {
                        cx.note(&mut b, &x);
                        if cx.liens(&mut b, sid(5), &["Fermer"]).is_some() {
                            geste = Some(Geste::Menu(None));
                        }
                    }
                },
            }
            b.y += 8.0 * dp;
        }
        // Les réglages des axes du Modeleur
        {
            cx.section(&mut b, "AXES DU MODELEUR");
            let (dp, pale) = (cx.dp, cx.couleurs().pale);
            let h = (cx.commande() * 0.8).round();
            let xl = b.x + 70.0 * dp;
            for (j, libelle) in ["longueur", "pas", "taille"].iter().enumerate() {
                let y = b.y + 3.0 * dp;
                cx.text_at(b.x, y + h / 2.0, libelle, 13.5, pale);
                let r = Rect::new(xl, y, (b.x + b.w - xl).min(140.0 * dp), h);
                let cle = sub_id(CHAMPS_AXES, f as usize * 4 + j);
                match self.saisie.as_mut().filter(|s| s.cle == cle) {
                    Some(s) => clavier::champ_dans(cx, &b, r, cle, "", &mut s.ed, &mut self.clavier, s.erreur, true),
                    None => {
                        let mut ed = Edition::new(&fr(self.gizmo[j]));
                        clavier::champ_dans(cx, &b, r, cle, "", &mut ed, &mut self.clavier, false, true);
                        if self.clavier.cible == Some(cle) && self.saisie.as_ref().map_or(true, |s| s.cle != cle) {
                            nouvelle = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::Axes(j), ed, erreur: false });
                        }
                    }
                }
                b.y += h + 6.0 * dp;
            }
            cx.note(&mut b, "Longueur des axes, pas des graduations (cotées aux entiers), taille des graduations par rapport au pas. Toucher le repère X Y Z, en bas à gauche du Modeleur, montre ou cache les axes.");
        }
        // L'étape choisie vient de changer : faire défiler le moins possible pour
        // montrer sa ligne et ses champs (le haut d'abord s'ils dépassent la vue).
        let (id_corps, vue) = (b.id(), b.rect());
        let mut decale = 0.0;
        if let (true, Some((y0, y1))) = (amener, bloc) {
            if y1 > vue.bottom() {
                decale = (y1 - vue.bottom()).min(y0 - vue.y);
            } else if y0 < vue.y {
                decale = y0 - vue.y;
            }
        }
        let vu = (e.uid, e.choisie.clone());
        cx.body_end(b, &mut self.scrolls);
        if amener && (bloc.is_some() || vu.1.is_none()) {
            self.vu.insert(f, vu);
        }
        if decale != 0.0 {
            if let Some(x) = self.scrolls.get_mut(&id_corps) {
                x.0 += decale;
            }
        }
        if let Some(c) = choix {
            if let Some(e) = self.verses[vi].edition.as_mut() {
                e.choisie = c;
            }
            self.structure = None;
        }
        if let Some((etape, aspect)) = aspect_choisi {
            if let Err(x) = self.changer_aspect(vi, etape.as_deref(), &aspect) {
                self.avis_modeleur = Some(x);
            }
        }
        if basculer_proposes {
            self.proposes_ouverts = !self.proposes_ouverts;
        }
        if let Some(t) = tag_ajoute {
            // Le champ des tags en cours de saisie est validé d'abord
            if self.saisie.as_ref().is_some_and(|s| s.champ == Champ::TagsBrique) && !self.valider_saisie() {
                self.saisie = None;
            }
            if let Err(x) = self.ajouter_tag(vi, &t) {
                self.avis_modeleur = Some(x);
            }
        }
        if basculer_familles {
            self.familles_ouvertes = !self.familles_ouvertes;
        }
        if let Some(t) = famille_choisie {
            if let Err(x) = self.choisir_famille(vi, &t) {
                self.avis_modeleur = Some(x);
            }
        }
        if let Some(g) = geste {
            let id = self.verses[vi].edition.as_ref().and_then(|e| e.choisie.clone()).unwrap_or_default();
            if let Err(x) = self.geste(f, vi, id, g) {
                self.avis_modeleur = Some(x);
            }
        }
        // Un autre champ prend le focus : le précédent est validé d'abord
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_modeleur = None;
            self.saisie = Some(n);
        }
        if let Some(a) = action {
            self.action_copie(vi, a);
        }
    }

    /// Les glyphes 3D des slots de la copie `e` (origine CSG en `-d`) : le cube de
    /// chaque slot, répétitions comprises (vif pour le slot choisi, terne pour les
    /// autres), et autour du slot choisi les degrés de liberté de ses liaisons, en
    /// simulation (jaune) et à l'assemblage (violet).
    fn glyphes_slots(&self, e: &Copie, d: [f32; 3]) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let g = crate::glyphes::glyphes();
        let choisi = e.slot.as_deref();
        let meca = self.meca_vue();
        let mut o = Vec::new();
        for s in &e.brique.slots {
            let est = Some(s.id.as_str()) == choisi;
            let q = s.quaternion;
            // Les degrés de liberté du slot choisi : (0 simulation, 1 assemblage)
            let mut libres: Vec<(usize, &Ddl)> = Vec::new();
            if let (true, Some(m)) = (est, meca) {
                for l in m.liaisons.iter().filter(|l| l.paires.iter().any(|(a, b)| *a == s.type_id || *b == s.type_id)) {
                    libres.extend(l.ddl.iter().map(|x| (0, x)));
                    libres.extend(l.ddl_assemblage.iter().map(|x| (1, x)));
                }
            }
            for (_, p) in s.etendre() {
                let p: [f32; 3] = std::array::from_fn(|i| (p[i] - d[i] as f64) as f32);
                let quat = |q: slots::Quat| -> [f32; 4] { q.map(|x| x as f32) };
                o.push((g.cube[if est { 0 } else { 1 }].clone(), placement(p, quat(q)), 1.0));
                for (k, l) in &libres {
                    // Un cardan (7.20) : une rotation autour de chaque axe du croisillon
                    if l.genre == "cardan" {
                        let (a, b) = slots::axes_cardan(l.axe.map(|x| x as f64));
                        for u in [a, b] {
                            o.push((g.rotation[*k].clone(), placement(p, quat(slots::produit(q, slots::depuis_z(u)))), 1.0));
                        }
                        continue;
                    }
                    let axe = slots::depuis_z(l.axe.map(|x| x as f64));
                    let place = placement(p, quat(slots::produit(q, axe)));
                    let formes: Vec<&[Arc<Maillage>; 2]> = match l.genre.as_str() {
                        "rotation" => vec![&g.rotation],
                        "translation" => vec![&g.translation],
                        "ball" => vec![&g.rotule],
                        "cylindrical" => vec![&g.rotation, &g.translation],
                        _ => Vec::new(),
                    };
                    for f in formes {
                        o.push((f[*k].clone(), place, 1.0));
                    }
                }
            }
        }
        o
    }

    /// Applique un geste de l'édition des slots à la copie de travail du verse `vi`.
    fn geste_slot(&mut self, vi: usize, g: GesteSlot) -> Result<(), String> {
        let defaut = self.catalogue.as_ref().and_then(|c| c.meca()).and_then(|m| m.types.first()).map(|t| t.id.clone());
        let angle = self.angle_slot;
        // Un repère se résout avant de prendre la copie de travail
        let sur_repere = match g {
            GesteSlot::PoserRepere(k, inverse) => {
                let nom = self.verses.get(vi).and_then(|v| v.edition.as_ref()).map(|e| e.brique.nom.clone()).unwrap_or_default();
                Some(self.slot_sur_repere(k, inverse, &nom)?)
            }
            _ => None,
        };
        let graine = &mut self.graine;
        let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("pas de copie de travail")?;
        let i = e.slot.as_ref().and_then(|id| e.brique.slots.iter().position(|s| &s.id == id));
        let avant = e.brique.slots.clone();
        let sl = &mut e.brique.slots;
        match g {
            GesteSlot::Choisir(c) => {
                e.slot = c;
                self.choix_type = false;
                return Ok(());
            }
            GesteSlot::MenuType => {
                self.choix_type = !self.choix_type;
                return Ok(());
            }
            GesteSlot::Ajouter => {
                let t = i.map(|i| sl[i].type_id.clone()).or(defaut).unwrap_or_default();
                let id = slots::nouvel_id(sl, graine);
                sl.push(slots::neuf(id.clone(), t));
                e.slot = Some(id);
            }
            GesteSlot::Dupliquer => {
                let i = i.ok_or("aucun slot choisi")?;
                let mut s = sl[i].clone();
                s.id = slots::nouvel_id(sl, graine);
                e.slot = Some(s.id.clone());
                sl.insert(i + 1, s);
            }
            GesteSlot::Supprimer => {
                let i = i.ok_or("aucun slot choisi")?;
                sl.remove(i);
                e.slot = sl.get(i).or(sl.last()).map(|s| s.id.clone());
            }
            GesteSlot::Type(t) => {
                sl[i.ok_or("aucun slot choisi")?].type_id = t;
                self.choix_type = false;
            }
            GesteSlot::Tourner(axe, degres) => {
                let s = &mut sl[i.ok_or("aucun slot choisi")?];
                s.quaternion = slots::normer(slots::produit(slots::autour(axe, degres / 90.0 * angle), s.quaternion));
            }
            GesteSlot::Droit => sl[i.ok_or("aucun slot choisi")?].quaternion = slots::DROIT,
            GesteSlot::AjouterRepetition => {
                let s = &mut sl[i.ok_or("aucun slot choisi")?];
                let pris: Vec<[f64; 3]> = s.repetitions.iter().map(|r| r.pas).collect();
                let pas = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]].into_iter().find(|p| !pris.contains(p)).unwrap_or([1.0, 0.0, 0.0]);
                s.repetitions.push(Repetition { nombre: 2, pas });
            }
            GesteSlot::RetirerRepetition(k) => {
                let s = &mut sl[i.ok_or("aucun slot choisi")?];
                if k < s.repetitions.len() {
                    s.repetitions.remove(k);
                }
            }
            GesteSlot::PoserRepere(..) => {
                let s = &mut sl[i.ok_or("aucun slot choisi")?];
                if let Some((p, q)) = sur_repere {
                    s.position = p;
                    s.quaternion = q;
                }
            }
        }
        if e.brique.slots != avant {
            e.revision += 1;
            self.abandon = None;
        }
        Ok(())
    }

    /// Ce que montre une cellule en mode Liste des slots : les slots de la copie de
    /// travail et les champs du slot choisi ; ou pourquoi il n'y a rien (aussi pour
    /// le mode Slots sans copie de travail).
    fn contenu_slots(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let Some(vi) = self.cellules.get(&f).map(|c| c.verse) else { return };
        let mut b = cx.body(sub_id(LISTE_SLOTS, f as usize), r, &self.scrolls);
        let v = &self.verses[vi];
        let Some(e) = v.edition.clone() else {
            cx.section(&mut b, "SLOTS");
            let n = v.instances().len();
            let pourquoi = if n > 1 {
                format!("Ce verse contient {n} briques : les slots s'éditent sur un verse d'une seule brique.")
            } else {
                "Les slots s'éditent sur un verse d'une seule brique : choisis-en une dans le panneau Briques.".into()
            };
            cx.note(&mut b, &pourquoi);
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        // La méca en cours de modification, s'il y en a une
        let meca = self.meca_copie.as_ref().map(|x| &x.meca).or_else(|| self.catalogue.as_ref().and_then(|c| c.meca()));
        let nom_type = |id: &str| -> String {
            match meca.and_then(|m| m.nom_type(id)) {
                Some(n) => n.to_string(),
                None if id.is_empty() => "sans type".into(),
                None => id.to_string(),
            }
        };
        let types: Vec<(String, String)> = meca.map(|m| m.types.iter().map(|t| (t.id.clone(), t.nom.clone())).collect()).unwrap_or_default();
        let sl = &e.brique.slots;
        let choisi = e.slot.as_ref().and_then(|id| sl.iter().find(|s| &s.id == id));
        // Les liaisons qui citent le type du slot choisi
        let mut liaisons: Vec<String> = Vec::new();
        if let (Some(s), Some(m)) = (choisi, meca) {
            for l in &m.liaisons {
                let autres: Vec<String> = l
                    .paires
                    .iter()
                    .filter_map(|(a, b)| if *a == s.type_id { Some(b) } else if *b == s.type_id { Some(a) } else { None })
                    .map(|t| nom_type(t))
                    .collect();
                if autres.is_empty() {
                    continue;
                }
                let nom = if l.nom.is_empty() { l.id.clone() } else { l.nom.clone() };
                let soudee = if l.genre == "weld" { ", soudée" } else { "" };
                let asm = if l.ddl_assemblage.is_empty() { "aucun degré de liberté à l'assemblage".to_string() } else { format!("assemblage : {}", ddls(&l.ddl_assemblage)) };
                liaisons.push(format!("« {nom} » avec {}{soudee} ; {asm}", autres.join(", ")));
            }
        }
        let inconnu = |t: &str| meca.is_some() && meca.and_then(|m| m.nom_type(t)).is_none();
        cx.section(&mut b, &format!("SLOTS · {}", e.brique.nom.to_uppercase()));
        let etat = if !self.modifiee(&e) { "copie de travail, non modifiée".to_string() } else { format!("copie de travail, {} modifications", e.revision) };
        let origine = if e.brique.origine.is_empty() { String::new() } else { format!(" · copie de {}", e.brique.origine) };
        let total: usize = sl.iter().map(|s| s.compte()).sum();
        cx.note(&mut b, &format!("{} · {etat}{origine} · {total} slots", e.brique.id));
        let action = liens_copie(cx, &mut b, sub_id(ACTIONS_SLOTS, f as usize), &e, self.abandon, self.modifiee(&e));
        if let Some(x) = &self.avis_modeleur {
            cx.note(&mut b, x);
        }
        let mut geste: Option<GesteSlot> = None;
        let mut nouvelle: Option<Saisie> = None;
        let gid = |k: usize| sub_id(GESTES_SLOT, f as usize * 16 + k);
        if cx.liens(&mut b, gid(0), &["Ajouter un slot"]).is_some() {
            geste = Some(GesteSlot::Ajouter);
        }
        if sl.is_empty() {
            cx.note(&mut b, "Aucun slot. « Ajouter un slot » en pose un à l'origine de la brique, orienté comme elle.");
        }
        let amener = self.vu.get(&f) != Some(&(e.uid, e.slot.clone()));
        let mut bloc: Option<(f32, f32)> = None;
        for (n, s) in sl.iter().enumerate() {
            let est = e.slot.as_deref() == Some(s.id.as_str());
            let mut details = Vec::new();
            if est {
                details.push((format!("{} · type {}", s.id, if s.type_id.is_empty() { "aucun" } else { &s.type_id }), inconnu(&s.type_id)));
                if inconnu(&s.type_id) {
                    details.push(("Ce type n'est pas dans la méca.".to_string(), true));
                }
                details.push((format!("orientation : {}", slots::orientation(s.quaternion)), false));
                if s.compte() > 1 {
                    details.push((format!("{} slots en tout", s.compte()), false));
                }
                if liaisons.is_empty() {
                    details.push(("Aucune liaison de la méca ne cite ce type.".to_string(), false));
                }
                for l in &liaisons {
                    details.push((format!("liaison {l}"), false));
                }
            }
            let mut resume = format!("({} ; {} ; {})", fr(s.position[0]), fr(s.position[1]), fr(s.position[2]));
            if s.compte() > 1 {
                let dims: Vec<String> = s.repetitions.iter().map(|r| r.nombre.to_string()).collect();
                resume += &format!(" × {}", dims.join(" × "));
            }
            let l = LigneArbre {
                niveau: 0,
                guides: Vec::new(),
                dernier: true,
                enfants: false,
                role: String::new(),
                nom: format!("{}.\u{a0}{}", n + 1, nom_type(&s.type_id)),
                resume,
                defaut: s.type_id.is_empty() || inconnu(&s.type_id),
                choisie: est,
                details,
            };
            let y_ligne = b.y;
            if cx.ligne_arbre(&mut b, sub_id(LIGNES_SLOTS, f as usize * 10_000 + n), &l) {
                geste = Some(GesteSlot::Choisir(if est { None } else { Some(s.id.clone()) }));
            }
            if !est {
                continue;
            }
            // Les champs du slot choisi
            let cle = |rang: usize| move |j: usize| sub_id(CHAMPS_SLOT, (f as usize * 100 + rang) * 4 + j);
            if cx.liens(&mut b, gid(1), &[if self.choix_type { "Garder le type" } else { "Changer le type" }]).is_some() {
                geste = Some(GesteSlot::MenuType);
            }
            if self.choix_type {
                let l: Vec<String> = types.iter().map(|t| if t.0 == s.type_id { format!("{} (actuel)", t.1) } else { t.1.clone() }).collect();
                if l.is_empty() {
                    cx.note(&mut b, "La méca n'a aucun type de slot : crée-en un dans le panneau Méca.");
                } else {
                    let r: Vec<&str> = l.iter().map(|x| x.as_str()).collect();
                    if let Some(k) = cx.liens(&mut b, gid(2), &r) {
                        geste = Some(GesteSlot::Type(types[k].0.clone()));
                    }
                }
            }
            let pos: Vec<(Champ, String)> = (0..3).map(|k| (Champ::Position(k), fin(s.position[k]))).collect();
            rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, cle(0), "position", pos, vi, &s.id);
            rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, cle(1), "tourner de", vec![(Champ::Angle, fr(self.angle_slot))], vi, &s.id);
            let a = fr(self.angle_slot.abs());
            let tours: Vec<String> = ["X", "Y", "Z"].iter().flat_map(|x| [format!("{x} +{a}°"), format!("{x} −{a}°")]).collect();
            let mut r: Vec<&str> = tours.iter().map(|x| x.as_str()).collect();
            r.push("Remettre droit");
            match cx.liens(&mut b, gid(3), &r) {
                Some(6) => geste = Some(GesteSlot::Droit),
                Some(k) => geste = Some(GesteSlot::Tourner(k / 2, if k % 2 == 0 { 90.0 } else { -90.0 })),
                None => {}
            }
            // Les repères de la métrologie (3.10) : le slot sur le point, son Z selon
            // l'axe du repère, ou à l'opposé
            if !self.metro.reperes.is_empty() {
                let noms: Vec<String> = self.metro.reperes.iter().map(|x| x.nom.clone()).collect();
                let r: Vec<&str> = noms.iter().map(|x| x.as_str()).collect();
                cx.note(&mut b, "Poser sur (Z selon l'axe du repère) :");
                if let Some(k) = cx.liens(&mut b, gid(6), &r) {
                    geste = Some(GesteSlot::PoserRepere(k, false));
                }
                cx.note(&mut b, "Poser sur, Z inversé :");
                if let Some(k) = cx.liens(&mut b, gid(7), &r) {
                    geste = Some(GesteSlot::PoserRepere(k, true));
                }
            }
            for (k, rep) in s.repetitions.iter().enumerate() {
                let mut ch = vec![(Champ::Repetition(k, 0), rep.nombre.to_string())];
                ch.extend((0..3).map(|j| (Champ::Repetition(k, j + 1), fin(rep.pas[j]))));
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, cle(2 + k), &format!("répét. {}", k + 1), ch, vi, &s.id);
            }
            let mut l = vec!["Ajouter une répétition".to_string()];
            l.extend((0..s.repetitions.len()).map(|k| format!("Retirer la {}", k + 1)));
            let r: Vec<&str> = l.iter().map(|x| x.as_str()).collect();
            match cx.liens(&mut b, gid(4), &r) {
                Some(0) => geste = Some(GesteSlot::AjouterRepetition),
                Some(k) => geste = Some(GesteSlot::RetirerRepetition(k - 1)),
                None => {}
            }
            if !s.repetitions.is_empty() {
                cx.note(&mut b, "Répétition : le nombre de slots, puis le pas x y z de l'un au suivant.");
            }
            match cx.liens(&mut b, gid(5), &["Dupliquer", "Supprimer"]) {
                Some(0) => geste = Some(GesteSlot::Dupliquer),
                Some(_) => geste = Some(GesteSlot::Supprimer),
                None => {}
            }
            b.y += 8.0 * cx.dp;
            bloc = Some((y_ligne, b.y));
        }
        // Le slot choisi vient de changer : le montrer
        let (id_corps, vue) = (b.id(), b.rect());
        let mut decale = 0.0;
        if let (true, Some((y0, y1))) = (amener, bloc) {
            if y1 > vue.bottom() {
                decale = (y1 - vue.bottom()).min(y0 - vue.y);
            } else if y0 < vue.y {
                decale = y0 - vue.y;
            }
        }
        cx.body_end(b, &mut self.scrolls);
        if amener && (bloc.is_some() || e.slot.is_none()) {
            self.vu.insert(f, (e.uid, e.slot.clone()));
        }
        if decale != 0.0 {
            if let Some(x) = self.scrolls.get_mut(&id_corps) {
                x.0 += decale;
            }
        }
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_modeleur = None;
            self.saisie = Some(n);
        }
        if let Some(g) = geste {
            // Un geste valide d'abord le champ en cours
            if self.valider_saisie() {
                self.saisie = None;
                if let Err(x) = self.geste_slot(vi, g) {
                    self.avis_modeleur = Some(x);
                }
            }
        }
        if let Some(a) = action {
            self.action_copie(vi, a);
        }
    }

    /// En mode Slots, dans la cellule `f` (rectangle `c`) : toucher le cube d'un
    /// slot le choisit (les glyphes eux-mêmes sont des objets 3D, `glyphes_slots`).
    fn dessiner_slots(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let Some(cel) = self.cellules.get(&f) else { return };
        let Some(e) = self.verses.get(cel.verse).and_then(|v| v.edition.as_ref()) else { return };
        // Le maillage est recentré : l'origine CSG est en -décalage
        let d = if e.brique.csg.is_some() {
            match self.rendus.get(&self.cle_prete(e.cle())).and_then(|r| r.maillage.as_ref()) {
                Some(m) => m.decalage,
                None => return,
            }
        } else {
            [0.0; 3]
        };
        let (_, mvp, _) = vue(&cel.cam, c);
        let proj = projection(mvp, c);
        // Pixels par unité de la scène à la profondeur 1
        let px = c.h / (2.0 * (FOV.to_radians() / 2.0).tan());
        let mut touche: Option<String> = None;
        let mut k = 0;
        for s in &e.brique.slots {
            for (_, p) in s.etendre() {
                let o: [f32; 3] = std::array::from_fn(|i| (p[i] - d[i] as f64) as f32);
                let Some((q, w)) = proj(o) else { continue };
                // La zone de toucher couvre le cube, au moins 22 dp
                let z = (crate::glyphes::COTE * 0.6 * px / w).max(11.0 * cx.dp).min(40.0 * cx.dp);
                if c.contains(q[0], q[1]) && cx.ui.click(sub_id(SLOTS_3D, f as usize * 1000 + k), Rect::new(q[0] - z, q[1] - z, 2.0 * z, 2.0 * z), None) {
                    touche = Some(s.id.clone());
                }
                k += 1;
            }
        }
        if let Some(id) = touche {
            self.active = f;
            let vi = cel.verse;
            if let Some(e) = self.verses[vi].edition.as_mut() {
                e.slot = Some(id);
            }
            self.choix_type = false;
        }
    }

    /// Enregistrer, enregistrer une copie ou abandonner la copie de travail du
    /// verse `vi` (les liens de `liens_copie`).
    fn action_copie(&mut self, vi: usize, a: &str) {
        match a {
            "Enregistrer une copie" => self.avis_modeleur = Some(self.enregistrer(vi, true).unwrap_or_else(|x| x)),
            "Enregistrer" => self.avis_modeleur = Some(self.enregistrer(vi, false).unwrap_or_else(|x| x)),
            "Abandonner" => self.abandon = self.verses[vi].edition.as_ref().map(|e| e.uid),
            "Confirmer l'abandon" => {
                self.verses[vi].edition = None;
                self.abandon = None;
                self.saisie = None;
                self.avis_modeleur = Some("Modifications abandonnées.".into());
            }
            _ => {}
        }
    }

    /// Le mode de la cellule `f`.
    fn mode(&self, f: CelluleId) -> u32 {
        self.surface.mode(f).unwrap_or(0)
    }

    /// Les copies de travail du modeleur : un verse d'une seule brique en reçoit une
    /// dès qu'une de ses cellules passe en mode Modeleur, Étapes ou Recette ; une
    /// copie non modifiée s'en va quand plus aucune cellule n'est dans ces modes, ou quand le
    /// verse change de brique.
    fn suivre_editions(&mut self) {
        let mut modeleur = vec![false; self.verses.len()];
        // Les slots s'éditent aussi sur une brique sans arbre CSG
        let mut slots = vec![false; self.verses.len()];
        for (f, mode, _) in self.surface.disposer(Rect::new(0.0, 0.0, 1.0, 1.0)) {
            let Some(c) = self.cellules.get(&f) else { continue };
            let t = match mode {
                MODE_MODELEUR | MODE_ETAPES | MODE_RECETTE => &mut modeleur,
                MODE_SLOTS | MODE_LISTE_SLOTS => &mut slots,
                _ => continue,
            };
            if let Some(x) = t.get_mut(c.verse) {
                *x = true;
            }
        }
        for (i, m) in modeleur.into_iter().enumerate() {
            let voulu = m || slots[i];
            let v = &self.verses[i];
            let a_jour = v.edition.as_ref().is_some_and(|e| v.brique() == Some(&e.brique.id));
            if v.edition.as_ref().is_some_and(|e| e.revision == 0 && (!voulu || !a_jour)) {
                self.verses[i].edition = None;
            }
            let v = &self.verses[i];
            if !voulu || v.edition.is_some() {
                continue;
            }
            let Some(b) = v.brique().and_then(|id| self.brique_par_id(id)).filter(|b| b.csg.is_some() || slots[i]).cloned() else { continue };
            let uid = self.prochaine_edition;
            self.prochaine_edition += 1;
            self.verses[i].edition = Some(Copie { uid, revision: 0, brique: b, choisie: None, slot: None, ecart: Default::default() });
        }
    }

    /// Une brique par son id : dans le catalogue, sinon parmi celles qu'embarquent
    /// les constructions des verses.
    /// Si la copie de travail diffère de la brique enregistrée (sa date mise à
    /// part) : des allers-retours qui la ramènent à l'identique ne la disent plus
    /// modifiée. Comparé une fois par révision.
    /// Les tags des briques du catalogue que `deja` n'a pas (casse ignorée), les
    /// plus portés d'abord, puis dans l'ordre alphabétique (4.60).
    fn tags_proposes(&self, deja: &[String]) -> Vec<String> {
        let mut n: Vec<(String, usize)> = Vec::new();
        for b in self.catalogue.iter().flat_map(|c| c.briques.iter().chain(c.sans_csg.iter())) {
            for t in &b.tags {
                if deja.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
                    continue;
                }
                match n.iter_mut().find(|x| x.0.to_lowercase() == t.to_lowercase()) {
                    Some(x) => x.1 += 1,
                    None => n.push((t.clone(), 1)),
                }
            }
        }
        n.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        n.into_iter().map(|x| x.0).collect()
    }

    /// Les familles des briques du catalogue autres que `deja` (7.40), dans
    /// l'ordre naturel.
    fn familles_proposees(&self, deja: &str) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for b in self.catalogue.iter().flat_map(|c| c.briques.iter().chain(c.sans_csg.iter())) {
            if !b.famille.is_empty() && b.famille != deja && !v.contains(&b.famille) {
                v.push(b.famille.clone());
            }
        }
        v.sort_by(|a, b| ordre_naturel(a, b));
        v
    }

    /// La famille du verse `vi` devient `t` (7.40), le champ en cours de saisie
    /// validé d'abord.
    fn choisir_famille(&mut self, vi: usize, t: &str) -> Result<(), String> {
        if self.saisie.as_ref().is_some_and(|s| s.champ == Champ::FamilleBrique) && !self.valider_saisie() {
            self.saisie = None;
        }
        self.modifier(vi, "", &Champ::FamilleBrique, t)
    }

    /// Ajoute le tag `t` à la copie de travail du verse `vi`.
    fn ajouter_tag(&mut self, vi: usize, t: &str) -> Result<(), String> {
        let tags = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("plus de copie de travail")?.brique.tags.clone();
        let texte = tags.iter().map(|x| x.as_str()).chain(std::iter::once(t)).collect::<Vec<_>>().join(",");
        self.modifier(vi, "", &Champ::TagsBrique, &texte)
    }

    fn modifiee(&self, e: &Copie) -> bool {
        if e.revision == 0 {
            return false;
        }
        if let Some((_, m)) = e.ecart.get().filter(|x| x.0 == e.revision) {
            return m;
        }
        let texte = |b: &Brique| stock::ecrire_brique(b).lines().filter(|l| !l.starts_with("modifiee =")).collect::<Vec<_>>().join("\n");
        let m = self.brique_par_id(&e.brique.id).is_none_or(|b| texte(b) != texte(&e.brique));
        e.ecart.set(Some((e.revision, m)));
        m
    }

    /// Ce que le catalogue et la tête du mode Recette disent d'une brique : la ligne
    /// du rendu et ses remarques, puis le diagnostic de chaque niveau de détail (le
    /// niveau 0 de `rendu`, les autres de l'en-tête de leur fichier en cache, si
    /// `niveaux`).
    fn lignes_diagnostics(&mut self, br: &Brique, rendu: Option<Arc<Rendu>>, niveaux: bool) -> (Vec<String>, Vec<LigneDiagnostic>) {
        let mut notes = Vec::new();
        match &rendu {
            Some(r) => {
                notes.push(format!("Rendu : {}", r.resume()));
                notes.extend(r.remarques.iter().map(|x| format!("Remarque : {x}")));
            }
            None => notes.push("Rendu : calcul en cours…".into()),
        }
        let mut lignes = Vec::new();
        if br.csg.is_none() {
            return (notes, lignes);
        }
        let court = |d: &diagnostic::Diagnostic| match d.anomalies() {
            0 => format!("rien à signaler · {} triangles", d.triangles),
            1 => format!("1 anomalie · {} triangles", d.triangles),
            n => format!("{n} anomalies · {} triangles", d.triangles),
        };
        let detail = |d: &diagnostic::Diagnostic| {
            let mut l = d.lignes();
            l.push(format!("{} sommets, {} triangles, volume {:.4}", d.sommets, d.triangles, d.volume));
            l
        };
        for n in 0..if niveaux { csg::NIVEAUX } else { 1 } {
            let (texte, details, alerte) = if n == 0 {
                match &rendu {
                    Some(r) => match &r.diagnostic {
                        Some(d) => {
                            let mut l = detail(d);
                            if let Some((nom, genre, _)) = r.etapes_en_defaut.first() {
                                l.push(format!("première étape en défaut : {nom} ({genre})"));
                            }
                            (court(d), l, d.anomalies() > 0)
                        }
                        None => ("en cours…".into(), Vec::new(), false),
                    },
                    None => ("calcul en cours…".into(), Vec::new(), false),
                }
            } else {
                let en_cours = self.lod_tache.as_ref().is_some_and(|t| t.cle == (cle(br), n));
                match self.entete_lod(br, n) {
                    Some((_, Some(d))) => (court(&d), detail(&d), d.anomalies() > 0),
                    Some((t, None)) => (format!("sans diagnostic · {t} triangles"), Vec::new(), false),
                    None if en_cours => ("en cours de calcul".into(), Vec::new(), false),
                    None => {
                        let existe = self.dossier.as_ref().is_some_and(|d| crate::lod::chemin(d, &br.id, n).exists());
                        ((if existe { "périmé" } else { "absent" }).into(), Vec::new(), false)
                    }
                }
            };
            lignes.push(LigneDiagnostic { cle: (br.id.clone(), n), texte, details, alerte });
        }
        (notes, lignes)
    }

    fn brique_par_id(&self, id: &str) -> Option<&Brique> {
        self.catalogue.as_ref().and_then(|c| c.brique(id)).or_else(|| self.verses.iter().flat_map(|v| &v.assemblage.briques).find(|b| b.id == id))
    }

    /// Les clés de rendu de ce que montre le verse (sans doublon).
    fn cles(&self, v: &Verse) -> Vec<String> {
        if let Some(e) = &v.edition {
            let etape = e.choisie.as_deref().filter(|c| Some(*c) != e.racine());
            return std::iter::once(e.cle()).chain(etape.map(|x| e.cle_etape(x))).collect();
        }
        let mut t: Vec<String> = Vec::new();
        for b in &v.assemblage.briques {
            let c = cle(b);
            if !t.contains(&c) {
                t.push(c);
            }
        }
        t
    }

    /// Le verse de la cellule `f`.
    fn verse_de(&self, f: CelluleId) -> Option<&Verse> {
        self.cellules.get(&f).and_then(|c| self.verses.get(c.verse))
    }

    /// La brique choisie : celle du verse de la cellule active ; celle dont le
    /// catalogue montre le détail si ce verse est une construction.
    fn brique_choisie(&self) -> Option<&String> {
        match self.verse_de(self.active) {
            Some(v) if v.instances().len() <= 1 && v.a_charger.is_none() => v.brique(),
            _ => self.detail.as_ref(),
        }
    }

    /// Change la brique du verse de la cellule active ; si ce verse est une
    /// construction, la brique dont le catalogue montre le détail, sans toucher au verse.
    /// Le catalogue ne change la brique d'un verse que s'il en a une seule (ou aucune) ;
    /// sinon il montre seulement le détail de celle choisie.
    fn choisir(&mut self, brique: Option<String>) {
        let fige = self.verrouillee(self.active);
        let Some(vi) = self.cellules.get(&self.active).map(|c| c.verse).filter(|vi| *vi < self.verses.len()) else {
            self.detail = brique;
            return;
        };
        let v = &self.verses[vi];
        let change = v.brique() != brique.as_ref();
        if fige && change {
            self.bilan_import = Some(format!("La cellule qui montre « {} » est verrouillée : ouvre son cadenas pour changer de brique.", v.nom));
        } else if v.edition.as_ref().is_some_and(|e| self.modifiee(e)) && change {
            self.bilan_import = Some(format!("Le verse « {} » a une copie modifiée de sa brique : enregistre-la ou abandonne-la (mode Étapes) avant de changer de brique.", v.nom));
        } else if v.instances().len() <= 1 && v.a_charger.is_none() && (brique.is_some() || v.libre()) {
            if change {
                if let Err(e) = self.mettre_brique(vi, brique) {
                    self.bilan_import = Some(e);
                }
            }
        } else {
            self.detail = brique;
        }
    }

    /// La seule brique du verse `vi` devient `brique` (à la même pose ; posée à
    /// l'origine dans un verse vide), ou s'enlève. Une construction enregistrée
    /// passe en brouillon.
    fn mettre_brique(&mut self, vi: usize, brique: Option<String>) -> Result<(), String> {
        let b = match &brique {
            Some(id) => Some(self.brique_par_id(id).cloned().ok_or("brique introuvable")?),
            None => None,
        };
        let meca = self.meca_vue().cloned();
        let lib = self.bibliotheque();
        let mut graine = self.graine;
        let k = self.brouillon_mut(vi)?;
        if k.instances.len() > 1 {
            return Err("ce verse contient plusieurs briques".into());
        }
        match (b, k.instances.first_mut()) {
            (Some(b), Some(x)) => x.brique = b.id.clone(),
            (Some(b), None) => {
                let id = slots::id_libre("in-", |_| false, &mut graine);
                k.instances.push(Instance { id, brique: b.id.clone(), position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] });
            }
            (None, _) => k.instances.clear(),
        }
        let mut sources: Vec<Brique> = self.catalogue.as_ref().map(|c| c.briques().iter().chain(&c.sans_csg).cloned().collect()).unwrap_or_default();
        let k = Arc::make_mut(&mut self.verses[vi].assemblage);
        sources.extend(k.briques.iter().cloned());
        stock::completer(k, &sources, meca.as_ref(), &[], &lib);
        self.graine = graine;
        self.verses[vi].edition = None;
        for g in self.cellules.iter().filter(|(_, c)| c.verse == vi).map(|(g, _)| *g).collect::<Vec<_>>() {
            self.selection.remove(&g);
        }
        self.ecrire_brouillon(vi)
    }

    /// La copie de travail et l'étape (sinon la brique entière) d'une clé de rendu du
    /// modeleur.
    fn edition_de(&self, c: &str) -> Option<(&Copie, Option<String>)> {
        let (k, etape) = c.split_once('/').map_or((c, None), |(k, e)| (k, Some(e.to_string())));
        self.verses.iter().filter_map(|v| v.edition.as_ref()).find(|e| e.cle() == k).map(|e| (e, etape))
    }

    /// Ce qu'il faut calculer pour une clé de rendu : l'arbre (pour une étape du
    /// modeleur, l'arbre évalué à partir d'elle), la couleur, et s'il faut
    /// diagnostiquer chaque étape.
    /// Les teintes du rendu de clé `c` (comme pour son calcul).
    fn palette_cle(&self, c: &str) -> Option<csg::Palette> {
        if let Some((e, _)) = self.edition_de(c) {
            return Some(self.palette_rendu(&e.brique));
        }
        self.definition(c).map(|b| self.palette_rendu(b))
    }

    /// Reteint tous les rendus après un changement d'aspects : la forme ne change
    /// pas, rien n'est recalculé.
    fn reteindre(&mut self) {
        self.teintes += 1;
        let cles: Vec<String> = self.rendus.keys().cloned().collect();
        for k in cles {
            let Some(p) = self.palette_cle(&k) else { continue };
            if let Some(r) = self.rendus.get_mut(&k) {
                if let Some(m) = &r.maillage {
                    let mut n = (**r).clone();
                    n.maillage = Some(Arc::new(m.reteint(&p)));
                    *r = Arc::new(n);
                }
            }
        }
    }

    fn a_calculer(&self, c: &str) -> Option<(Arbre, csg::Palette, bool, Option<String>)> {
        if let Some((e, etape)) = self.edition_de(c) {
            return Some((e.brique.csg.clone()?, self.palette_rendu(&e.brique), etape.is_none(), etape));
        }
        self.definition(c).and_then(|b| Some((b.csg.clone()?, self.palette_rendu(b), false, None)))
    }

    /// Les teintes d'un rendu de la brique `b` : sa couleur pour les faces neutres,
    /// puis celles des aspects de son arbre ; son propre aspect, s'il en a un,
    /// couvre tout.
    fn palette_rendu(&self, b: &Brique) -> csg::Palette {
        let teinte = |a: &crate::modele::Aspect| (std::array::from_fn(|i| a.couleur[i] as f32 / 255.0), Some(a.brillance as f32));
        let aspect = |id: &str| self.aspect_de(id).map(teinte);
        let noms = b.csg.as_ref().map(crate::modele::aspects_de).unwrap_or_default();
        // Les faces sans aspect propre : l'aspect de la brique, sinon le gris
        let neutre = aspect(&b.aspect).unwrap_or((std::array::from_fn(|i| GRIS_NEUTRE[i] as f32 / 255.0), None));
        let mut teintes = vec![neutre];
        teintes.extend(noms.iter().map(|id| aspect(id).unwrap_or(neutre)));
        csg::Palette { teintes }
    }

    /// La brique d'une clé de rendu : dans le catalogue, sinon parmi celles
    /// qu'embarquent les constructions des verses. Seulement si elle a un arbre CSG.
    fn definition(&self, c: &str) -> Option<&Brique> {
        let catalogue = self.catalogue.as_ref().map(|c| c.briques()).unwrap_or(&[]);
        let embarquees = self.verses.iter().flat_map(|v| &v.assemblage.briques);
        catalogue.iter().chain(embarquees).find(|b| b.csg.is_some() && cle(b) == c)
    }

    /// Ouvre la construction `i` du catalogue dans un nouveau verse, montré par la
    /// cellule active (le verse qu'elle quitte reste, dans le menu des verses).
    /// Renvoie le nom du verse.
    fn ouvrir(&mut self, i: usize) -> Result<String, String> {
        let k = self.catalogue.as_ref().and_then(|c| c.constructions.get(i)).ok_or("construction introuvable")?.clone();
        let nom = self.nom_libre(|n| if n == 1 { k.nom.clone() } else { format!("{} ({n})", k.nom) });
        let mut v = Verse::vide(nom.clone());
        v.assemblage = Arc::new(k);
        self.verses.push(v);
        let i = self.verses.len() - 1;
        if let Some(c) = self.cellules.get_mut(&self.active) {
            c.verse = i;
        }
        Ok(nom)
    }

    /// Les objets du verse à dessiner : le maillage de chaque brique posée, et sa
    /// place (rotation par le quaternion, puis translation). Une brique seule est à
    /// l'origine. Ce qui n'est pas encore calculé, ou sans CSG, manque.
    /// En mode Modeleur, l'étape choisie de la copie de travail en couleur pleine,
    /// la brique entière en fantôme autour. La transparence de chaque objet est le
    /// troisième terme (1 : opaque).
    fn objets(&self, v: &Verse, mode: u32) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        let maillage = |c: &String| self.rendus.get(c).and_then(|r| r.maillage.clone());
        let un = math::scale(1.0);
        if let Some(e) = &v.edition {
            let entiere = maillage(&self.cle_prete(e.cle()));
            // Les glyphes des slots, vus au travers de la brique
            if mode == MODE_SLOTS {
                let decalage = match (&e.brique.csg, &entiere) {
                    (None, _) => Some([0.0; 3]),
                    (Some(_), Some(m)) => Some(m.decalage),
                    _ => None,
                };
                let mut o = decalage.map(|d| self.glyphes_slots(e, d)).unwrap_or_default();
                o.extend(entiere.map(|m| (m, un, 0.45)));
                return o;
            }
            let etape = e.choisie.as_deref().filter(|c| mode == MODE_MODELEUR && Some(*c) != e.racine());
            let Some(etape) = etape else { return entiere.map(|m| (m, un, 1.0)).into_iter().collect() };
            let mut o: Vec<(Arc<Maillage>, Mat4, f32)> = maillage(&self.cle_prete(e.cle_etape(etape))).map(|m| (m, un, 1.0)).into_iter().collect();
            o.extend(entiere.map(|m| (m, un, FANTOME)));
            return o;
        }
        let k = &v.assemblage;
        let cles: HashMap<&str, String> = k.briques.iter().map(|b| (b.id.as_str(), cle(b))).collect();
        k.instances.iter().filter_map(|i| Some((maillage(cles.get(i.brique.as_str())?)?, placement(i.position, i.rotation), 1.0))).collect()
    }

    /// Tout ce que montre le verse est calculé (ou ne peut pas l'être : sans CSG).
    fn pret(&self, v: &Verse) -> bool {
        let t = self.cles(v);
        !t.is_empty() && t.iter().all(|c| self.rendus.contains_key(c) || (self.definition(c).is_none() && self.edition_de(c).is_none()))
    }

    /// Le rendu de la brique choisie, s'il est calculé.
    fn rendu_choisi(&self) -> Option<&Arc<Rendu>> {
        // Le verse de la cellule active a une copie de travail : son rendu
        if let Some(e) = self.verse_de(self.active).and_then(|v| v.edition.as_ref()) {
            return self.rendus.get(&e.cle());
        }
        self.brique_choisie().and_then(|b| self.brique_par_id(b)).and_then(|b| self.rendus.get(&cle(b)))
    }

    /// Ce que les cellules ont changé dans le pavage : une cellule née d'un partage
    /// reprend le verse et la caméra de celle d'où elle vient ; une cellule fermée
    /// emporte les siens. Puis la cellule dont on a touché la barre devient active.
    fn suivre_surface(&mut self) {
        for ch in self.surface.changements() {
            match ch {
                Changement::Partagee { de, nouvelle } => {
                    // La nouvelle moitié reprend la vue de l'autre ; aucune ne se
                    // recadre (l'icône Recadrer le fait à la demande)
                    let c = self.cellules.get(&de).cloned().unwrap_or(Cellule { verse: 0, cam: HOME, cadree: None, eclairage: Eclairage::Standard, axes: true, verrou: false, vue_axe: None, fond: None });
                    self.cellules.insert(nouvelle, c);
                }
                Changement::Fermee { id, .. } => {
                    // Le verse que plus aucune cellule ne montre disparaît avec elle
                    if let Some(c) = self.cellules.remove(&id) {
                        if !self.cellules.values().any(|x| x.verse == c.verse) {
                            self.oublier_verse(c.verse);
                        }
                    }
                }
                Changement::Mode { .. } => {}
            }
        }
        if let Some(f) = self.surface.touchee.take() {
            self.active = f;
        }
        // La cellule active a pu se fermer : la première prend sa place
        if !self.cellules.contains_key(&self.active) {
            if let Some((f, _, _)) = self.surface.disposer(Rect::new(0.0, 0.0, 1.0, 1.0)).first() {
                self.active = *f;
            }
        }
    }

    /// Retire le verse `v` ; les cellules qui montrent un verse suivant suivent
    /// son nouveau rang. Le dernier verse reste.
    fn oublier_verse(&mut self, v: usize) {
        if v >= self.verses.len() || self.verses.len() == 1 {
            return;
        }
        // Les classes choisies suivent le rang des verses : oubliées
        self.classe_choisie.clear();
        self.liaison_choisie.clear();
        // Son assemblage en cours part avec lui
        if let (true, Some(d)) = (self.verses[v].brouillon, &self.dossier) {
            Stock::new(d).effacer_brouillon(&self.verses[v].assemblage.id);
        }
        self.verses.remove(v);
        for c in self.cellules.values_mut() {
            if c.verse > v {
                c.verse -= 1;
            } else if c.verse == v {
                c.verse = 0;
            }
        }
    }

    /// Le premier nom `nom(n)`, n = 1, 2…, qu'aucun verse ne porte.
    fn nom_libre(&self, nom: impl Fn(usize) -> String) -> String {
        (1..).map(nom).find(|x| !self.verses.iter().any(|v| &v.nom == x)).unwrap_or_default()
    }

    /// Le cache du niveau 0 pour une clé de rendu : seulement une brique enregistrée
    /// (pas une copie de travail).
    fn cache_de(&self, c: &str) -> Option<Cache> {
        let dossier = self.dossier.as_ref()?;
        // Une copie de travail non modifiée a la géométrie de la brique enregistrée
        let (b, suffit) = match self.edition_de(c) {
            Some((e, None)) if e.revision == 0 => (&e.brique, false),
            Some(_) => return None,
            None => (self.definition(c)?, true),
        };
        let empreinte = crate::lod::empreinte(b, 0);
        let ecrire = self.catalogue.as_ref().is_some_and(|k| k.briques().iter().any(|x| x.id == b.id && x.csg.is_some() && crate::lod::empreinte(x, 0) == empreinte));
        Some(Cache { chemin: crate::lod::chemin(dossier, &b.id, 0), empreinte, ecrire, suffit })
    }

    /// L'en-tête du niveau `n` de la brique en cache, s'il est à jour (lu une fois).
    fn entete_lod(&mut self, b: &Brique, n: usize) -> Option<(usize, Option<diagnostic::Diagnostic>)> {
        let empreinte = self.empreintes.entry((cle(b), n)).or_insert_with(|| crate::lod::empreinte(b, n)).clone();
        let dossier = self.dossier.as_ref()?;
        let chemin = crate::lod::chemin(dossier, &b.id, n);
        self.lod_entetes.entry((b.id.clone(), n, empreinte.clone())).or_insert_with(|| crate::lod::entete(&chemin, &empreinte)).clone()
    }

    /// La signature du rendu de clé `c` d'une copie de travail : l'empreinte de sa
    /// racine, celle de son étape s'il en montre une, ses teintes. Calculée une fois
    /// par clé (une révision ne change plus).
    fn signature_de(&mut self, c: &str) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        if let Some(s) = self.signatures.get(c) {
            return Some(*s);
        }
        let (e, etape) = self.edition_de(c)?;
        let a = e.brique.csg.as_ref()?;
        let cles = csg::empreintes(a, csg::Finesse::niveau(0));
        let cle = |x: &str| a.etapes.iter().position(|y| y.id == x).and_then(|i| cles.get(i).copied());
        let mut h = std::collections::hash_map::DefaultHasher::new();
        cle(&a.racine)?.hash(&mut h);
        if let Some(x) = &etape {
            (x, cle(x)?).hash(&mut h);
        }
        for (couleur, brillance) in &self.palette_rendu(&e.brique).teintes {
            couleur.map(f32::to_bits).hash(&mut h);
            brillance.map(f32::to_bits).hash(&mut h);
        }
        let s = h.finish();
        self.signatures.insert(c.to_string(), s);
        Some(s)
    }

    /// Une révision de copie de travail dont rien de ce que montre son rendu n'a
    /// changé (une chose libre modifiée, pour le rendu de la brique) reprend celui
    /// de la révision d'avant, complet, sans calcul.
    fn reprendre_rendus(&mut self, voulues: &[String]) {
        for c in voulues {
            if self.rendus.contains_key(c) {
                continue;
            }
            let Some((uid, rev, suite)) = cle_edition(c) else { continue };
            let Some(s) = self.signature_de(c) else { continue };
            let avant = self
                .rendus
                .iter()
                .filter(|(k, r)| !r.diagnostics_en_cours && self.signatures.get(*k) == Some(&s) && cle_edition(k).is_some_and(|(u, r, x)| u == uid && x == suite && r < rev))
                .max_by_key(|(k, _)| cle_edition(k).map(|x| x.1))
                .map(|(_, r)| r.clone());
            if let Some(r) = avant {
                let suite = suite.to_string();
                self.rendus.retain(|k, _| cle_edition(k).map_or(true, |(u, r, x)| u != uid || x != suite || r >= rev));
                self.rendus.insert(c.clone(), r);
            }
        }
        let calcul = self.calcul.as_ref().map(|x| x.0.clone());
        self.signatures.retain(|k, _| self.rendus.contains_key(k) || voulues.contains(k) || calcul.as_ref() == Some(k));
    }

    /// Abandonne le calcul en cours : son fil s'arrête avant l'étape suivante et ne
    /// publie plus rien.
    fn arreter_calcul(&mut self) {
        if let Some(a) = self.annule.take() {
            a.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        csg::avancer(self.avancement.as_deref(), |a| a.arret = true);
        self.calcul = None;
        self.debut_calcul = None;
        self.avancement = None;
    }

    /// Quand rien d'autre ne se calcule : les niveaux de détail des briques du
    /// catalogue (celles montrées d'abord) qui manquent au cache ou sont périmés,
    /// un à la fois.
    fn suivre_lod(&mut self, voulues: &[String]) {
        if let Some(t) = &self.lod_tache {
            if !t.fini.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            self.lod_tache = None;
            self.lod_entetes.clear();
        }
        let (Some(dossier), Some(k)) = (self.dossier.clone(), self.catalogue.as_ref()) else { return };
        let mut briques: Vec<&Brique> = k.briques().iter().filter(|b| b.csg.is_some()).collect();
        briques.sort_by_key(|b| !voulues.contains(&cle(b)));
        // Quelques fichiers regardés par image, pas plus
        let mut vus = 0;
        let mut a_faire = None;
        'cherche: for b in briques {
            for n in 0..csg::NIVEAUX {
                if !self.lod_vus.insert((cle(b), n)) {
                    continue;
                }
                let (chemin, empreinte) = (crate::lod::chemin(&dossier, &b.id, n), crate::lod::empreinte(b, n));
                if !crate::lod::valide(&chemin, &empreinte) {
                    a_faire = Some((b.clone(), n, chemin, empreinte));
                    break 'cherche;
                }
                vus += 1;
                if vus >= 4 {
                    return;
                }
            }
        }
        let Some((b, n, chemin, empreinte)) = a_faire else { return };
        let fini = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let suivi = Arc::new(csg::Suivi::default());
        let nom = if b.nom.is_empty() { b.id.clone() } else { b.nom.clone() };
        let palette = self.palette_rendu(&b);
        self.lod_tache = Some(TacheLod { quoi: format!("{nom} · niveau {n}"), fini: fini.clone(), suivi: suivi.clone(), cle: (cle(&b), n) });
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(|| {
                let Some(arbre) = &b.csg else { return };
                let e = csg::evaluer_finesse(arbre, Some(&suivi), csg::Finesse::niveau(n));
                if csg::arrete(Some(&suivi)) {
                    return;
                }
                if e.volume.is_some() || !e.surfaces.is_empty() {
                    let d = e.volume.as_ref().map(diagnostic::diagnostiquer);
                    if csg::arrete(Some(&suivi)) {
                        return;
                    }
                    if let Err(x) = crate::lod::ecrire(&chemin, &empreinte, e.volume.as_ref(), &e.surfaces, &crate::modele::aspects_de(arbre), &palette, d.as_ref(), &e.remarques) {
                        crate::android::log(&format!("cache des rendus : {x}"));
                    }
                }
            });
            fini.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }

    /// Les rendus demandés : la brique choisie d'abord, puis celles des verses
    /// montrés (la cellule active en premier).
    fn voulues(&self) -> Vec<String> {
        let mut voulues: Vec<String> = self.brique_choisie().and_then(|b| self.brique_par_id(b)).map(cle).into_iter().collect();
        let mut ids: Vec<CelluleId> = self.cellules.keys().copied().collect();
        ids.sort_by_key(|f| (*f != self.active, *f));
        for f in ids {
            voulues.extend(self.verse_de(f).map(|v| self.cles(v)).unwrap_or_default());
        }
        voulues
    }

    /// Du travail attend l'image suivante, sans événement pour la demander : un
    /// rendu à lancer (une brique vient d'être choisie), une cellule à cadrer.
    fn en_attente(&self) -> bool {
        let a_lancer = self.calcul.is_none() && self.voulues().iter().any(|c| !self.rendus.contains_key(c) && self.a_calculer(c).is_some());
        let a_cadrer = self.cellules.iter().any(|(f, c)| !matches!(self.mode(*f), MODE_RESEAU | MODE_MAILLAGE) && self.verses.get(c.verse).is_some_and(|v| v.contenu().is_some() && self.pret(v) && c.cadree != v.contenu()));
        a_lancer || a_cadrer || self.copie_a_faire()
    }

    /// Une brique montrée en Modeleur, Étapes, Recette ou Slots dont la copie de
    /// travail n'est pas encore faite, ou est celle d'une autre brique (elle le sera
    /// à l'image suivante, par `suivre_editions`).
    fn copie_a_faire(&self) -> bool {
        self.cellules.iter().any(|(f, x)| {
            let slots = matches!(self.mode(*f), MODE_SLOTS | MODE_LISTE_SLOTS);
            (slots || matches!(self.mode(*f), MODE_MODELEUR | MODE_ETAPES | MODE_RECETTE))
                && self.verses.get(x.verse).is_some_and(|v| {
                    v.brique().and_then(|id| self.brique_par_id(id)).is_some_and(|b| b.csg.is_some() || slots)
                        // Une copie modifiée reste : rien à attendre
                        && v.edition.as_ref().is_none_or(|e| e.revision == 0 && v.brique() != Some(&e.brique.id))
                })
        })
    }

    /// Recueille le calcul fini, et lance celui de la brique choisie s'il manque.
    fn suivre_calcul(&mut self) {
        if let Some((id, res)) = &self.calcul {
            let fini = res.lock().ok().and_then(|mut x| x.take());
            if let Some(rendu) = fini {
                let id = id.clone();
                // Un rendu montré avant ses diagnostics : le calcul continue
                if !rendu.diagnostics_en_cours {
                    self.calcul = None;
                    self.debut_calcul = None;
                    self.avancement = None;
                    self.annule = None;
                }
                // Les révisions plus anciennes de la même copie ne servent plus
                if let Some((uid, rev, suite)) = cle_edition(&id) {
                    let suite = suite.to_string();
                    self.rendus.retain(|k, _| cle_edition(k).map_or(true, |(u, r, s)| u != uid || s != suite || r >= rev));
                }
                let mut rendu = rendu;
                if self.teintes != self.teintes_du_calcul {
                    if let (Some(m), Some(p)) = (&rendu.maillage, self.palette_cle(&id)) {
                        rendu.maillage = Some(Arc::new(m.reteint(&p)));
                    }
                }
                self.rendus.insert(id, Arc::new(rendu));
            }
        }
        let voulues = self.voulues();
        // Une brique qui n'est plus demandée (une autre choisie, sa cellule fermée,
        // la copie modifiée depuis) : son calcul est abandonné
        if self.calcul.as_ref().is_some_and(|(id, _)| !voulues.contains(id)) {
            self.arreter_calcul();
        }
        self.reprendre_rendus(&voulues);
        // Un calcul à la fois ; pendant ses seuls diagnostics (le rendu est déjà
        // montré), seule une révision plus récente de la même copie de travail les
        // interrompt : ils sont devenus inutiles
        let courant = self.calcul.as_ref().map(|(id, _)| id.clone());
        let diagnostics = courant.as_ref().is_some_and(|id| self.rendus.contains_key(id));
        if courant.is_some() && !diagnostics {
            return;
        }
        let mut choix = voulues.iter().filter(|c| !self.rendus.contains_key(*c)).find_map(|c| self.a_calculer(c).map(|x| (c.clone(), x)));
        if choix.is_none() && courant.is_none() {
            // Un rendu resté sans ses diagnostics (interrompus) : le reprendre en entier
            choix = voulues.iter().filter(|c| self.rendus.get(*c).is_some_and(|r| r.diagnostics_en_cours)).find_map(|c| self.a_calculer(c).map(|x| (c.clone(), x)));
        }
        let Some((id, (arbre, palette, toutes, etape))) = choix else {
            if courant.is_none() {
                self.suivre_lod(&voulues);
            }
            return;
        };
        if let Some(cur) = &courant {
            let plus_recente = match (cle_edition(cur), cle_edition(&id)) {
                (Some((u1, r1, s1)), Some((u2, r2, s2))) => u1 == u2 && s1 == s2 && r2 > r1,
                _ => false,
            };
            if !plus_recente {
                return;
            }
        }
        if courant.is_some() {
            self.arreter_calcul();
        }
        // Le calcul de fond des niveaux de détail laisse la place (il sera repris)
        if let Some(t) = self.lod_tache.take() {
            csg::avancer(Some(&t.suivi), |a| a.arret = true);
            self.lod_vus.remove(&t.cle);
        }
        let suivi = Arc::new(csg::Suivi::default());
        let annule = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cache = self.cache_de(&id);
        // Une copie de travail : la mémoire de ses étapes, et la signature de son rendu
        let memoire = self.edition_de(&id).map(|_| self.memoire.clone());
        self.signature_de(&id);
        self.calcul = Some((id, calculer(arbre, palette, toutes, etape, suivi.clone(), annule.clone(), cache, memoire)));
        self.teintes_du_calcul = self.teintes;
        self.debut_calcul = Some(std::time::Instant::now());
        self.avancement = Some(suivi);
        self.annule = Some(annule);
    }


    /// Chaque cellule se cadre une fois sur la brique de son verse, quand son rendu est
    /// prêt. Après `Surface::frame`, pour connaître la forme des cellules.
    fn cadrer_cellules(&mut self) {
        let mut ids: Vec<CelluleId> = self.cellules.keys().copied().collect();
        ids.sort();
        for f in ids {
            if self.mode(f) == MODE_RESEAU {
                self.cadrer_cellule_reseau(f);
                continue;
            }
            // Une cellule Maillage se cadre sur chaque nouveau maillage choisi
            if self.mode(f) == MODE_MAILLAGE {
                let contenu = self.contenu_cadre_maillage();
                if contenu.is_some() && self.cellules.get(&f).is_some_and(|c| c.cadree != contenu) {
                    if let Some(c) = self.cellules.get_mut(&f) {
                        c.cadree = contenu;
                    }
                    self.cadrer(f);
                }
                continue;
            }
            // Une cellule Aperçu se cadre sur chaque nouvelle procédure choisie
            if self.mode(f) == MODE_APERCU {
                let contenu = self.apercu.as_ref().filter(|a| Some(&a.id) == self.procedure_choisie.as_ref() && a.resultat.is_ok()).map(|a| format!("procedure:{}", a.id));
                if contenu.is_some() && self.cellules.get(&f).is_some_and(|c| c.cadree != contenu) {
                    if let Some(c) = self.cellules.get_mut(&f) {
                        c.cadree = contenu;
                    }
                    self.cadrer(f);
                }
                continue;
            }
            let Some(v) = self.verse_de(f) else { continue };
            let contenu = v.contenu();
            if contenu.is_some() && self.pret(v) && self.cellules[&f].cadree != contenu {
                if let Some(c) = self.cellules.get_mut(&f) {
                    c.cadree = contenu;
                }
                self.cadrer(f);
            }
        }
    }

    /// Cadre la cellule `f` sur la brique de son verse, sinon la vue de départ.
    fn cadrer(&mut self, f: CelluleId) {
        if self.mode(f) == MODE_RESEAU {
            self.cadrer_reseau(f);
            return;
        }
        let objets = match self.mode(f) {
            MODE_APERCU => self.objets_apercu(),
            MODE_MAILLAGE => self.objets_maillage(),
            _ => self.verse_de(f).map(|v| self.objets(v, 0)).unwrap_or_default(),
        };
        let cam = match boite(&objets) {
            None => HOME,
            Some((min, max)) => {
                let centre: [f32; 3] = std::array::from_fn(|i| (min[i] + max[i]) / 2.0);
                let rayon = (0..3).map(|i| (max[i] - min[i]) / 2.0).map(|x| x * x).sum::<f32>().sqrt().max(0.05);
                // La sphère englobante tient dans le plus petit des deux angles de vue :
                // le vertical, ou l'horizontal d'une cellule plus étroite que haute
                let rapport = self.surface.placees().iter().find(|p| p.id == f).map_or(1.0, |p| p.contenu.w / p.contenu.h.max(1.0));
                let demi_v = FOV.to_radians() / 2.0;
                let demi = demi_v.min((demi_v.tan() * rapport).atan());
                Camera { dist: (rayon / demi.sin() * 1.15).clamp(DIST.0, DIST.1), target: centre, ..HOME }
            }
        };
        if let Some(c) = self.cellules.get_mut(&f) {
            c.cam.poser(cam);
        }
    }

    fn frappes(&mut self, cx: &mut Cx, zone: Rect, dt: f32) {
        for f in self.clavier.saisir(cx, zone, dt) {
            // Entrée referme le clavier ; dans le modeleur, seulement si la valeur
            // est acceptée
            let modeleur = self.saisie.as_ref().is_some_and(|s| self.clavier.cible == Some(s.cle));
            if self.clavier.cible == Some(ESSAI) {
                if self.essai.appliquer(f) {
                    self.clavier.fermer();
                }
            } else if modeleur {
                let Some(s) = self.saisie.as_mut() else { continue };
                s.erreur = false;
                if s.ed.appliquer(f) && self.valider_saisie() {
                    self.clavier.fermer();
                }
            }
        }
    }

    pub fn frame(&mut self, cx: &mut Cx, screen: Rect, dt: f32) -> Scene {
        cx.theme = self.theme;
        self.image_de_plus = false;
        self.suivre_calcul();
        self.suivre_apercu();
        // Le stockage est lu dès que l'accès aux fichiers est accordé
        if self.catalogue.is_none() && self.acces {
            self.relire();
        }
        self.suivre_constructions();
        self.suivre_editions();
        // Un champ du modeleur qui perd le focus est validé ; refusé, il revient à sa
        // valeur
        if self.saisie.as_ref().is_some_and(|s| self.clavier.cible != Some(s.cle)) && !self.valider_saisie() {
            self.saisie = None;
        }
        // La barre de l'application, tout en bas
        let hb = cx.commande().min(screen.h / 4.0);
        let barre = Rect::new(screen.x, screen.bottom() - hb, screen.w, hb);
        let screen = Rect::new(screen.x, screen.y, screen.w, screen.h - hb);
        // Le clavier ouvert prend le bas de l'écran, ou flotte par-dessus ; ses frappes
        // vont au champ qui a le focus
        let (screen, zone_clavier) = self.clavier.reserver(cx, screen);
        let flottant = self.clavier.reglages.flottant;
        if !flottant {
            self.frappes(cx, zone_clavier, dt);
        }
        let l = self.shell.layout(screen, dt);
        self.espace(cx, l.workspace);
        self.barre(cx, barre);
        for side in [Side::Start, Side::End] {
            self.panneau(cx, &l, side);
        }
        self.poignees(cx, &l, screen);
        // Flottant, le clavier déclare ses touches en dernier : elles passent devant tout ;
        // il se pose à côté du champ dessiné dans cette image (6.00)
        if flottant {
            let zone_clavier = self.clavier.placer(cx);
            self.frappes(cx, zone_clavier, dt);
        }
        self.clavier.dessiner(cx);
        let mut scene = self.scene(l.workspace);
        scene.fond = cx.couleurs().fond;
        scene
    }

    /// L'espace de travail : les cellules, chacune avec sa barre, sa vue 3D que les
    /// gestes pilotent et son icône Recadrer ; puis le menu ouvert d'une barre.
    fn espace(&mut self, cx: &mut Cx, r: Rect) {
        self.suivre_surface();
        let (verses, cellules) = (&self.verses, &self.cellules);
        let etiquette = |f: CelluleId| cellules.get(&f).and_then(|c| verses.get(c.verse)).map(|v| v.nom.clone()).unwrap_or_default();
        let placees = self.surface.frame(cx, r, &MODES, &etiquette, Some(self.active), &|mode| mode == MODE_ASSEMBLEUR);
        self.cadrer_cellules();
        self.suivre_graphes();
        // Le cadenas des cellules Assembleur, à droite de la zone d'état de leur barre
        for p in &placees {
            let (e, h) = (p.etat, p.barre.h);
            if self.mode(p.id) != MODE_ASSEMBLEUR || e.w < h {
                continue;
            }
            let ferme = self.cellules.get(&p.id).is_some_and(|c| c.verrou);
            if cx.cadenas(sub_id(VERROU, p.id as usize), Rect::new(e.right() - h, e.y, h, h), ferme) {
                self.active = p.id;
                self.verrouiller(p.id, !ferme);
            }
        }
        // Un doigt posé sur une brique d'une cellule Assembleur la saisit
        let zones: Vec<(CelluleId, Rect)> = placees.iter().map(|p| (p.id, p.contenu)).collect();
        let neufs = cx.ui.doigts_neufs();
        self.gestes_assembleur(cx, &zones, &neufs);
        self.gestes_reseau(cx, &zones, &neufs);
        self.gestes_profil(cx, &zones, &neufs);
        self.gestes_metrologie(cx, &zones, &neufs);
        // Un geste pilote la caméra de la cellule où il a commencé, qui devient active
        let g = cx.ui.take_gesture();
        let cible = g.at.and_then(|(x, y)| self.surface.cellule_en(x, y)).map(|p| (p.id, p.contenu));
        // Dans une cellule Graphe, un doigt déplace le dessin, deux le zooment
        if let Some((f, _)) = cible.filter(|(f, _)| self.mode(*f) == MODE_GRAPHE) {
            self.active = f;
            let v = self.vues_graphe.entry(f).or_insert((0.0, 0.0, 1.0));
            v.0 += g.orbit.0 + g.pan.0;
            v.1 += g.orbit.1 + g.pan.1;
            v.2 = (v.2 * g.zoom).clamp(0.2, 6.0);
        }
        // Dans une cellule Profil, un doigt déplace la toile, deux la zooment
        if let Some((f, _)) = cible.filter(|(f, _)| self.mode(*f) == MODE_PROFIL) {
            if let Some(v) = self.profil_vues.get_mut(&f) {
                self.active = f;
                let (dx, dy) = (g.orbit.0 + g.pan.0, g.orbit.1 + g.pan.1);
                v.centre[0] -= dx as f64 / v.k;
                v.centre[1] += dy as f64 / v.k;
                v.k = (v.k * g.zoom as f64).clamp(1e-3, 1e4);
            }
        }
        // Dans la vue d'axe d'une cellule Réseau, de même
        let axe = cible.filter(|(f, _)| self.vue_axe(*f).is_some());
        if let Some((f, _)) = axe {
            if let Some(v) = self.cellules.get_mut(&f).and_then(|c| c.vue_axe.as_mut()) {
                self.active = f;
                let (dx, dy) = (g.orbit.0 + g.pan.0, g.orbit.1 + g.pan.1);
                v.centre[0] -= dx as f64 / v.k;
                v.centre[1] += dy as f64 / v.k;
                v.k = (v.k * g.zoom as f64).clamp(1e-3, 1e4);
            }
        }
        if let Some((f, contenu)) = cible.filter(|(f, _)| axe.is_none() && self.cellules.contains_key(f) && self.en_3d(*f)) {
            self.active = f;
            let r = contenu;
            let c = &mut self.cellules.get_mut(&f).unwrap().cam;
            c.tourner(g.orbit.0, g.orbit.1);
            c.dist = (c.dist / g.zoom).clamp(DIST.0, DIST.1);
            // Déplacement à l'échelle de l'image : le cube suit les doigts
            let k = 2.0 * c.dist * (FOV.to_radians() / 2.0).tan() / r.h.max(1.0);
            let (right, up, _) = c.axes();
            for i in 0..3 {
                c.target[i] += -g.pan.0 * k * right[i] + g.pan.1 * k * up[i];
            }
        }
        // Recadrer, et à sa gauche l'interrupteur de l'éclairage : des icônes
        // discrètes dans le coin haut droit de chaque cellule
        let (h, m) = ((cx.commande() * 0.8).round(), cx.ecart());
        for p in &placees {
            let c = p.contenu;
            if self.mode(p.id) == MODE_RESEAU {
                self.contenu_reseau(cx, p.id, c);
                continue;
            }
            if self.mode(p.id) == MODE_MAILLAGE {
                self.contenu_maillage(cx, p.id, c);
                continue;
            }
            if !self.en_3d(p.id) {
                match self.mode(p.id) {
                    MODE_SLOTS | MODE_LISTE_SLOTS => self.contenu_slots(cx, p.id, c),
                    MODE_GRAPHE => self.contenu_graphe(cx, p.id, c),
                    MODE_RECETTE => self.contenu_recette(cx, p.id, c),
                    MODE_NOMENCLATURE => self.contenu_nomenclature(cx, p.id, c),
                    MODE_PROCEDURES => self.contenu_procedures(cx, p.id, c),
                    MODE_PROFIL => self.contenu_profil(cx, p.id, c),
                    _ => self.contenu_modeleur(cx, p.id, c),
                }
                continue;
            }
            // Seule une cellule plus petite qu'une icône n'en montre aucune
            if c.h <= h + 2.0 * m || c.w <= h + 2.0 * m {
                continue;
            }
            if self.mode(p.id) == MODE_APERCU {
                self.legende_apercu(cx, c);
            }
            // Les axes, puis les slots par-dessus
            if self.mode(p.id) == MODE_MODELEUR || self.mode(p.id) == MODE_SLOTS {
                self.dessiner_axes(cx, p.id, c);
            }
            if self.mode(p.id) == MODE_SLOTS {
                self.dessiner_slots(cx, p.id, c);
            }
            if self.mode(p.id) == MODE_ASSEMBLEUR {
                self.dessiner_assembleur(cx, p.id, c);
            }
            // Les mesures et leur lecture, sous les icônes du coin (3.00)
            self.dessiner_metrologie(cx, p.id, c);
            // Dans le coin haut gauche, tant que la vue montre un rendu relu du cache
            let depuis_cache = self.verse_de(p.id).is_some_and(|v| self.cles(v).into_iter().any(|k| self.rendus.get(&self.cle_prete(k)).is_some_and(|r| r.depuis_cache)));
            if depuis_cache {
                let pale = cx.couleurs().pale;
                cx.icon(Rect::new(c.x + m, c.y + m, h, h).inset(h * 0.22), Icon::Cache, pale);
            }
            if cx.icone_discrete(sub_id(RECADRER, p.id as usize), coin(c, 0, h, m), Icon::Cadrer) {
                self.active = p.id;
                self.cadrer(p.id);
            }
            // Le trackball, à gauche de Recadrer (7.10) : en accent quand il est mis
            let boule = self.cellules.get(&p.id).is_some_and(|x| x.cam.boule.is_some());
            if cx.icone_discrete(sub_id(TRACKBALL, p.id as usize), coin(c, 1, h, m), Icon::Trackball) {
                self.active = p.id;
                if let Some(x) = self.cellules.get_mut(&p.id) {
                    x.cam.trackball(!boule);
                }
            }
            if boule {
                let accent = cx.couleurs().accent;
                let r = coin(c, 1, h, m);
                cx.icon(r.inset(r.w * 0.22), Icon::Trackball, accent);
            }
            let e = self.cellules.get(&p.id).map_or(Eclairage::Standard, |x| x.eclairage);
            if cx.icone_discrete(sub_id(ECLAIRAGE, p.id as usize), coin(c, 2, h, m), Icon::Interrupteur(e.position())) {
                self.active = p.id;
                if let Some(x) = self.cellules.get_mut(&p.id) {
                    x.eclairage = e.suivant();
                }
            }
            // L'outil de métrologie, à gauche de l'éclairage (3.00)
            self.icone_metrologie(cx, p.id, coin(c, 3, h, m));
        }
        // Le menu ouvert d'une barre, par-dessus les cellules
        let cellules = &self.cellules;
        let montre = |v: usize, sauf: Option<CelluleId>| cellules.iter().any(|(g, c)| Some(*g) != sauf && c.verse == v);
        let noms: Vec<(String, bool)> = self.verses.iter().enumerate().map(|(i, v)| (v.nom.clone(), !montre(i, None))).collect();
        let verses = &self.verses;
        let perte = |f: CelluleId| {
            let v = cellules.get(&f)?.verse;
            let x = verses.get(v).filter(|_| !montre(v, Some(f)))?;
            // Un verse vide se quitte sans confirmation
            (!x.est_vide()).then(|| x.nom.clone())
        };
        let choix = self.surface.dessus(cx, &MODES, &noms, &|f| cellules.get(&f).map(|c| c.verse), &perte);
        if let Some((f, choix)) = choix {
            self.montrer_verse(f, choix);
        }
        self.suivre_surface();
    }

    /// L'espace de travail en texte (`espace.txt`) : le pavage, la cellule active,
    /// chaque verse (son nom, sa brique ou l'id de sa construction) et chaque cellule (son verse, sa caméra, la
    /// brique sur laquelle elle s'est cadrée).
    pub fn ecrire_espace(&self) -> String {
        let mut s = String::from("# Espace de travail de Briques : le pavage en cellules, les verses, et ce que\n# montre chaque cellule. Réécrit par l'application, relu à son lancement et à\n# chaque retour. camera = lacet tangage distance x y z (point visé).\n\n");
        s += &format!("pavage = {}\n", self.surface.ecrire_avec(&cle_mode));
        s += &format!("active = {}\n", self.active);
        if self.gizmo != GIZMO {
            s += &format!("axes = {} {} {}\n", self.gizmo[0], self.gizmo[1], self.gizmo[2]);
        }
        // Les branches dépliées du panneau Briques (7.40)
        if !self.branches_ouvertes.is_empty() {
            let mut l: Vec<&str> = self.branches_ouvertes.iter().map(|x| x.as_str()).collect();
            l.sort_by(|a, b| ordre_naturel(a, b));
            s += &format!("branches = {}\n", l.join(" | "));
        }
        for (i, v) in self.verses.iter().enumerate() {
            s += &format!("\n[verse {}]\nnom = {}\n", i + 1, v.nom);
            if let Some(id) = v.a_charger.as_ref().or(Some(&v.assemblage.id).filter(|id| !id.is_empty())) {
                s += &format!("{} = {id}\n", if v.brouillon { "brouillon" } else { "construction" });
            }
            if let Some(o) = v.origine.as_ref().filter(|_| v.brouillon) {
                s += &format!("origine = {o}\n");
            }
            // Un assemblage libre s'écrit ici : ses briques suivent le catalogue
            if v.libre() {
                if !v.assemblage.nom.is_empty() {
                    s += &format!("assemblage = {}\n", v.assemblage.nom);
                }
                for i in v.instances() {
                    let (p, q) = (i.position, i.rotation);
                    s += &format!("instance = {} {} {} {} {} {} {} {} {}\n", i.id, i.brique, p[0], p[1], p[2], q[0], q[1], q[2], q[3]);
                }
            }
        }
        let mut ids: Vec<CelluleId> = self.cellules.keys().copied().collect();
        ids.sort();
        for f in ids {
            let c = &self.cellules[&f];
            let k = c.cam;
            s += &format!("\n[cellule {f}]\nverse = {}\ncamera = {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\n", c.verse + 1, k.yaw, k.pitch, k.dist, k.target[0], k.target[1], k.target[2]);
            // Le trackball est le mode par défaut (7.20) : l'orbite s'écrit « non »
            match k.boule {
                Some(q) => s += &format!("trackball = {:.6} {:.6} {:.6} {:.6}\n", q[0], q[1], q[2], q[3]),
                None => s += "trackball = non\n",
            }
            if let Some(b) = &c.cadree {
                s += &format!("cadree = {b}\n");
            }
            if c.eclairage != Eclairage::Standard {
                s += &format!("eclairage = {}\n", c.eclairage.nom());
            }
            if !c.axes {
                s += "axes = non\n";
            }
            if c.verrou {
                s += "verrou = oui\n";
            }
            if let Some(a) = c.vue_axe {
                s += &format!("vue = {} {} {} {}\n", a.plan.code(), a.centre[0], a.centre[1], a.k);
            }
            if let Some(fd) = &c.fond {
                s += &format!("fond = {} {}{}\n", if fd.visible { "oui" } else { "non" }, fd.opacite, fd.slot.as_ref().map_or(String::new(), |(k, id)| format!(" {} {id}", k + 1)));
                // Après le fond, qui doit exister quand il se relit (6.80)
                s += &format!("fond-plan = {}{}\n", fd.plan.code(), if fd.renverse { " renverse" } else { "" });
                if let Some(ps) = &fd.section {
                    s += &format!("fond-section = {} {}\n", ps.reseau, ps.place.code());
                }
            }
        }
        s
    }

    /// Relit `ecrire_espace`. Un pavage illisible laisse l'espace tel quel ; une
    /// cellule sans section garde le premier verse et la vue de départ ; un mode
    /// inconnu devient le premier ; les verses sont pris dans l'ordre de leur numéro.
    pub fn lire_espace(&mut self, texte: &str) {
        enum Section {
            Aucune,
            Verse(usize),
            Cellule(CelluleId),
        }
        let mode_de = |t: &str| Some(MODES.iter().position(|m| m.0.to_lowercase().replace(' ', "-") == t).unwrap_or(0) as u32);
        let (mut surface, mut active) = (None, None);
        let mut verses: std::collections::BTreeMap<usize, Verse> = Default::default();
        // Chaque cellule, avec le numéro de son verse dans le fichier
        let mut cellules: HashMap<CelluleId, (usize, Cellule)> = HashMap::new();
        let neuve = || (0, Cellule { verse: 0, cam: HOME, cadree: None, eclairage: Eclairage::Standard, axes: true, verrou: false, vue_axe: None, fond: None });
        let mut section = Section::Aucune;
        for l in texte.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(t) = l.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
                let mut m = t.split_whitespace();
                section = match (m.next(), m.next().and_then(|n| n.parse::<u64>().ok())) {
                    (Some("verse"), Some(n)) => Section::Verse(n as usize),
                    (Some("cellule"), Some(n)) => Section::Cellule(n),
                    _ => Section::Aucune,
                };
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match (&section, k) {
                (Section::Aucune, "pavage") => surface = Surface::lire_avec(v, &mode_de),
                (Section::Aucune, "active") => active = v.parse::<CelluleId>().ok(),
                (Section::Verse(n), "nom") => verses.entry(*n).or_insert(Verse::vide(String::new())).nom = v.to_string(),
                // D'avant la 0.52 : une brique seule, à l'origine
                (Section::Verse(n), "brique") if !v.is_empty() => {
                    let i = Instance { id: "in-1".into(), brique: v.to_string(), position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] };
                    Arc::make_mut(&mut verses.entry(*n).or_insert(Verse::vide(String::new())).assemblage).instances.push(i);
                }
                (Section::Verse(n), "assemblage") => Arc::make_mut(&mut verses.entry(*n).or_insert(Verse::vide(String::new())).assemblage).nom = v.to_string(),
                (Section::Verse(n), "construction") => verses.entry(*n).or_insert(Verse::vide(String::new())).a_charger = Some(v.to_string()).filter(|b| !b.is_empty()),
                (Section::Verse(n), "origine") => verses.entry(*n).or_insert(Verse::vide(String::new())).origine = Some(v.to_string()).filter(|b| !b.is_empty()),
                (Section::Verse(n), "brouillon") => {
                    let x = verses.entry(*n).or_insert(Verse::vide(String::new()));
                    x.a_charger = Some(v.to_string()).filter(|b| !b.is_empty());
                    x.brouillon = x.a_charger.is_some();
                }
                (Section::Verse(n), "instance") => {
                    // id brique px py pz qx qy qz qw
                    let m: Vec<&str> = v.split_whitespace().collect();
                    let n7: Vec<f32> = m.iter().skip(2).filter_map(|x| x.parse().ok()).collect();
                    if let ([id, brique, ..], [px, py, pz, qx, qy, qz, qw]) = (&m[..], &n7[..]) {
                        let i = Instance { id: id.to_string(), brique: brique.to_string(), position: [*px, *py, *pz], rotation: [*qx, *qy, *qz, *qw] };
                        Arc::make_mut(&mut verses.entry(*n).or_insert(Verse::vide(String::new())).assemblage).instances.push(i);
                    }
                }
                (Section::Cellule(f), "verse") => cellules.entry(*f).or_insert_with(neuve).0 = v.parse().unwrap_or(0),
                (Section::Cellule(f), "camera") => {
                    let n: Vec<f32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if let [yaw, pitch, dist, x, y, z] = n[..] {
                        let c = &mut cellules.entry(*f).or_insert_with(neuve).1.cam;
                        // Le mode reste ; en trackball, l'orientation de ces lacet et
                        // tangage, jusqu'à la ligne trackball qui la précise
                        let mut cam = Camera { yaw, pitch: pitch.clamp(-1.5, 1.5), dist: dist.clamp(DIST.0, DIST.1), target: [x, y, z], boule: None };
                        if c.boule.is_some() {
                            cam.boule = Some(cam.quat_orbite());
                        }
                        *c = cam;
                    }
                }
                (Section::Cellule(f), "trackball") if v.trim() == "non" => {
                    let c = &mut cellules.entry(*f).or_insert_with(neuve).1.cam;
                    c.boule = None;
                }
                (Section::Cellule(f), "trackball") => {
                    let n: Vec<f32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if let [x, y, z, w] = n[..] {
                        let c = &mut cellules.entry(*f).or_insert_with(neuve).1.cam;
                        c.boule = Some(quat_norme([x, y, z, w]));
                        c.suivre_regard();
                    }
                }
                (Section::Cellule(f), "axes") => cellules.entry(*f).or_insert_with(neuve).1.axes = v != "non",
                (Section::Cellule(f), "verrou") => cellules.entry(*f).or_insert_with(neuve).1.verrou = v == "oui",
                (Section::Cellule(f), "fond") => {
                    // fond = oui|non opacité [instance slot] : la construction en calque
                    let m: Vec<&str> = v.split_whitespace().collect();
                    if let [vis, op, reste @ ..] = &m[..] {
                        if let Ok(op) = op.parse::<f64>() {
                            let slot = match reste {
                                [k, id] => k.parse::<usize>().ok().and_then(|k| k.checked_sub(1)).map(|k| (k, id.to_string())),
                                _ => None,
                            };
                            cellules.entry(*f).or_insert_with(neuve).1.fond = Some(reseaux::Fond { visible: *vis == "oui", opacite: op.clamp(0.05, 1.0), slot, plan: crate::reseau::Plan::XZ, renverse: false, section: None });
                        }
                    }
                }
                (Section::Cellule(f), "fond-plan") => {
                    // fond-plan = plan [renverse] (6.80.1)
                    let m: Vec<&str> = v.split_whitespace().collect();
                    if let (Some(fd), Some(p)) = (cellules.entry(*f).or_insert_with(neuve).1.fond.as_mut(), m.first().and_then(|x| crate::reseau::Plan::de_code(x))) {
                        fd.plan = p;
                        fd.renverse = m.get(1) == Some(&"renverse");
                    }
                }
                (Section::Cellule(f), "fond-section") => {
                    // fond-section = réseau place (6.90)
                    let m: Vec<&str> = v.split_whitespace().collect();
                    if let (Some(fd), [id, place]) = (cellules.entry(*f).or_insert_with(neuve).1.fond.as_mut(), &m[..]) {
                        if let Some(place) = profils::PlaceSection::de_code(place) {
                            fd.section = Some(profils::PlanSection { reseau: id.to_string(), place });
                        }
                    }
                }
                (Section::Cellule(f), "vue") => {
                    // vue = plan cu cv k : la vue d'axe d'une cellule Réseau
                    let m: Vec<&str> = v.split_whitespace().collect();
                    let n: Vec<f64> = m.iter().skip(1).filter_map(|x| x.parse().ok()).filter(|x: &f64| x.is_finite()).collect();
                    if let (Some(plan), [cu, cv, k]) = (m.first().and_then(|p| crate::reseau::Plan::de_code(p)), &n[..]) {
                        cellules.entry(*f).or_insert_with(neuve).1.vue_axe = Some(reseaux::VueAxe { plan, centre: [*cu, *cv], k: k.clamp(1e-3, 1e4) });
                    }
                }
                (Section::Aucune, "branches") => self.branches_ouvertes = v.split('|').map(crate::modele::lire_famille).filter(|x| !x.is_empty()).collect(),
                (Section::Aucune, "axes") => {
                    let n: Vec<f64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if let [l, p, t] = n[..] {
                        if gizmo_valide([l, p, t]).is_ok() {
                            self.gizmo = [l, p, t];
                        }
                    }
                }
                (Section::Cellule(f), "eclairage") => cellules.entry(*f).or_insert_with(neuve).1.eclairage = Eclairage::de(v).unwrap_or_default(),
                (Section::Cellule(f), "cadree") => cellules.entry(*f).or_insert_with(neuve).1.cadree = Some(v.to_string()).filter(|b| !b.is_empty()),
                _ => {}
            }
        }
        let Some(surface) = surface else { return };
        let numeros: Vec<usize> = verses.keys().copied().collect();
        let mut verses: Vec<Verse> = verses.into_values().collect();
        for (i, v) in verses.iter_mut().enumerate() {
            if v.nom.is_empty() {
                v.nom = format!("Verse {}", i + 1);
            }
        }
        if verses.is_empty() {
            verses.push(Verse::vide("Verse 1".into()));
        }
        let mut gardees = HashMap::new();
        let ids: Vec<CelluleId> = surface.disposer(Rect::new(0.0, 0.0, 1.0, 1.0)).into_iter().map(|c| c.0).collect();
        for &f in &ids {
            let (n, mut c) = cellules.remove(&f).unwrap_or_else(neuve);
            c.verse = numeros.iter().position(|x| *x == n).unwrap_or(0);
            gardees.insert(f, c);
        }
        self.surface = surface;
        self.verses = verses;
        self.cellules = gardees;
        self.active = active.filter(|a| ids.contains(a)).unwrap_or(ids[0]);
    }

    /// La cellule `f` montre un autre verse, ou un verse nouveau.
    fn montrer_verse(&mut self, f: CelluleId, choix: Choix) {
        let i = match choix {
            Choix::Supprimer(i) => {
                // Seul un verse qu'aucune cellule ne montre se supprime
                if !self.cellules.values().any(|c| c.verse == i) {
                    self.oublier_verse(i);
                }
                return;
            }
            Choix::Element(i) if i < self.verses.len() => i,
            Choix::Element(_) => return,
            Choix::Nouveau => {
                let nom = self.nom_libre(|n| format!("Verse {n}"));
                self.verses.push(Verse::vide(nom));
                self.verses.len() - 1
            }
        };
        let avant = self.cellules.get(&f).map(|c| c.verse);
        if let Some(c) = self.cellules.get_mut(&f) {
            c.verse = i;
        }
        self.active = f;
        // Le verse quitté, que plus aucune cellule ne montre, disparaît
        if let Some(v) = avant.filter(|&v| v != i) {
            if !self.cellules.values().any(|c| c.verse == v) {
                self.oublier_verse(v);
            }
        }
    }

    /// La barre de l'application : une pastille aplatie par panneau à gauche, l'heure
    /// et la batterie à droite.
    fn barre(&mut self, cx: &mut Cx, r: Rect) {
        if r.h < 1.0 {
            return;
        }
        let (d, col) = (cx.dp, cx.couleurs());
        cx.ui.region_add(BARRE, r, crate::ui::Sense::Sink);
        cx.dl.rrect(r, 0.0, col.surface);
        cx.dl.rrect(Rect::new(r.x, r.y, r.w, d.max(1.0)), 0.0, col.ligne);
        for (i, &(p, _, icone, _)) in PANNEAUX.iter().enumerate() {
            let case = Rect::new(r.x + i as f32 * r.h, r.y, r.h, r.h);
            if cx.pastille_plate(sub_id(PASTILLES, i), case, icone, self.ouvert(p)) {
                self.basculer(p);
            }
        }
        // À droite : la batterie, puis l'heure tout au bord
        let mut x = r.right() - cx.pad();
        if let Some((h, m)) = self.heure {
            let s = format!("{h:02}:{m:02}");
            x -= cx.measure(&s, 15.0);
            cx.text_at(x, r.cy(), &s, 15.0, col.texte);
            x -= cx.pad();
        }
        if let Some((niveau, charge)) = self.batterie {
            let s = format!("{niveau} %");
            x -= cx.measure(&s, 13.0);
            cx.text_at(x, r.cy(), &s, 13.0, col.pale);
            let ic = (r.h * 0.5).round();
            x -= ic + 4.0 * d;
            cx.icon(Rect::new(x, r.cy() - ic / 2.0, ic, ic), Icon::Batterie { niveau, charge }, col.texte);
            x -= cx.pad() * 0.5;
        }
        // À gauche de la batterie : le pilotage (comme dans Flow), le petit
        // personnage orange armé, pâle désarmé ; un appui l'arme ou le désarme.
        // Devant lui, la version.
        let z = Rect::new(x - r.h, r.y, r.h, r.h);
        if cx.ui.click(PILOTE, z, None) {
            let arme = !crate::pilote::arme();
            if let Err(e) = crate::pilote::armer(arme, self.dossier.as_deref()) {
                crate::android::log(&format!("pilotage : {e}"));
            }
        }
        if cx.ui.pressed(PILOTE) {
            cx.dl.rrect(z, 0.0, col.puce);
        }
        dessiner_pilote(cx, z, crate::pilote::arme());
        x -= r.h;
        // « 2.00 », « 1.90 », « 2.00.1 » : le second nombre sur deux chiffres,
        // le correctif seulement s'il y en a un
        let v = {
            let n: Vec<&str> = env!("CARGO_PKG_VERSION").split('.').collect();
            let mineur = n.get(1).and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
            let mut v = format!("{}.{mineur:02}", n[0]);
            if let Some(c) = n.get(2).filter(|c| **c != "0") {
                v = format!("{v}.{c}");
            }
            v
        };
        let v = v.as_str();
        x -= cx.measure(v, 13.0);
        cx.text_at(x, r.cy(), v, 13.0, col.pale);
        // La place entre les pastilles des panneaux et la version : le texte qui
        // suit s'y tient, raccourci (sans l'étape, puis sans la phase…) plutôt que
        // de passer sur les pastilles
        let place = (x - cx.pad() - (r.x + PANNEAUX.len() as f32 * r.h + cx.pad())).max(0.0);
        let tenir = |cx: &mut Cx, essais: Vec<String>| essais.into_iter().find(|s| cx.measure(s, 13.0) <= place);
        // Devant la version, pendant une réévaluation : ce qui se fait (l'étape
        // en cours et combien sont faites), depuis combien de temps
        if let Some(t) = self.debut_calcul.filter(|_| self.calcul.is_some()) {
            let av = self.avancement.as_ref().and_then(|s| s.lock().ok().map(|a| a.clone())).unwrap_or_default();
            let phase = Some(av.phase.clone()).filter(|p| !p.is_empty() && p != "étapes");
            let compte = Some(format!("{}/{}", av.faites.min(av.total), av.total)).filter(|_| av.total > 0);
            let nom = Some(&av.etape).filter(|e| !e.is_empty() && av.phase != "maillage" && av.phase != "diagnostic").map(|e| {
                let mut nom: String = e.chars().take(28).collect();
                if e.chars().count() > 28 {
                    nom.push('…');
                }
                nom
            });
            let duree = format!("{} s", t.elapsed().as_secs());
            let joindre = |l: &[Option<&str>]| l.iter().flatten().copied().collect::<Vec<_>>().join(" · ");
            let (p, c, n) = (phase.as_deref(), compte.as_deref(), nom.as_deref());
            let essais = vec![
                joindre(&[Some("réévaluation"), p, c, n, Some(&duree)]),
                joindre(&[Some("réévaluation"), p, c, Some(&duree)]),
                joindre(&[p, c, Some(&duree)]),
                joindre(&[c, Some(&duree)]),
                duree.clone(),
            ];
            if let Some(s) = tenir(cx, essais) {
                x -= cx.pad() + cx.measure(&s, 13.0);
                cx.text_at(x, r.cy(), &s, 13.0, col.accent);
            }
        } else if let Some(t) = &self.lod_tache {
            // Sinon, le calcul de fond des niveaux de détail
            let essais = vec![format!("niveaux de détail · {}", t.quoi), t.quoi.clone(), "niveaux de détail".into()];
            if let Some(s) = tenir(cx, essais) {
                x -= cx.pad() + cx.measure(&s, 13.0);
                cx.text_at(x, r.cy(), &s, 13.0, col.pale);
            }
        }
    }

    /// Le panneau d'un côté : cadre, en-tête avec ✕, puis son contenu.
    fn panneau(&mut self, cx: &mut Cx, l: &Layout, side: Side) {
        let (panel, r) = if side == Side::Start { (&self.shell.start, l.start) } else { (&self.shell.end, l.end) };
        let k = cote(side);
        let Some(p) = self.contenus[k].filter(|_| panel.anim > 0.0) else { return };
        // Le cadre, et le trait sur la frontière avec l'espace de travail
        cx.ui.region_add(sub_id(id("panneau"), k), r, crate::ui::Sense::Sink);
        let (d, col, h) = (cx.dp, cx.couleurs(), cx.commande());
        cx.dl.rrect(r, 0.0, col.surface);
        let t = d.max(1.0);
        let bord = match (side, l.landscape) {
            (Side::Start, true) => Rect::new(r.right() - t, r.y, t, r.h),
            (Side::End, true) => Rect::new(r.x, r.y, t, r.h),
            (Side::Start, false) => Rect::new(r.x, r.bottom() - t, r.w, t),
            (Side::End, false) => Rect::new(r.x, r.y, r.w, t),
        };
        cx.dl.rrect(bord, 0.0, col.ligne);
        // L'en-tête : le titre ou les onglets à gauche, ✕ à droite
        let head = h + 12.0 * d;
        let fermer = Rect::new(r.right() - h - 6.0 * d, r.y + 6.0 * d, h, h);
        if cx.ui.click(sub_id(id("fermer-panneau"), k), fermer, None) {
            if side == Side::Start {
                self.shell.start.open = false;
            } else {
                self.shell.end.open = false;
            }
        }
        cx.dl.rrect(fermer, cx.theme.rayon(h), col.puce);
        cx.icon(fermer.inset(h * 0.25), Icon::Close, col.texte);
        cx.dl.rrect(Rect::new(r.x, r.y + head - d, r.w, d.max(1.0)), 0.0, col.ligne);
        let onglets = Rect::new(r.x + 12.0 * d, r.y + 6.0 * d, r.w - h - 30.0 * d, h);
        let corps = Rect::new(r.x, r.y + head, r.w, r.h - head);
        self.contenu_panneau(cx, p, onglets, corps);
    }

    /// Le contenu de chaque panneau.
    fn contenu_panneau(&mut self, cx: &mut Cx, p: Panneau, onglets: Rect, corps: Rect) {
        match p {
            Panneau::Interface => self.interface(cx, onglets, corps),
            Panneau::Aspects => self.panneau_aspects(cx, onglets, corps),
            Panneau::Profils => self.panneau_profils(cx, onglets, corps),
            _ => {
                let titre = PANNEAUX.iter().find(|e| e.0 == p).map_or("", |e| e.3);
                let texte = cx.couleurs().texte;
                cx.text_at(onglets.x, onglets.cy(), titre, 15.0, texte);
                self.panneau_catalogue(cx, p, corps);
            }
        }
    }

    /// Les panneaux du catalogue : les briques (celles qui ont leur arbre CSG), la méca,
    /// les constructions, lues dans le stockage de Briques.
    fn panneau_catalogue(&mut self, cx: &mut Cx, p: Panneau, corps: Rect) {
        let scroll = sub_id(id("corps-catalogue"), p as usize);
        let mut b = cx.body(scroll, corps, &self.scrolls);
        let Some(c) = self.catalogue.take() else {
            cx.paragraph(&mut b, "Rien n'est lu tant que l'accès à tous les fichiers n'est pas accordé (panneau Interface › Système).");
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        // Le fichier lu, ou pourquoi il ne l'est pas
        let relire;
        let mut importer: Option<usize> = None;
        let mut creer = false;
        let mut installer = false;
        let mut jeter_brique: Option<String> = None;
        let mut jeter_construction: Option<String> = None;
        let mut geste_meca: Option<GesteMeca> = None;
        let mut enregistrer_assemblage: Option<(usize, bool)> = None;
        let mut nouvelle: Option<Saisie> = None;
        let mut geste_import: Option<GesteImport> = None;
        // Le choix d'une brique attend que le catalogue soit remis en place : la
        // mettre dans le verse demande sa définition
        let mut choix_brique: Option<Option<String>> = None;
        let mut exporter_lod: Option<(String, usize)> = None;
        match p {
            Panneau::Briques => {
                if self.bilan_import.is_some() || !c.refus.is_empty() {
                    cx.section(&mut b, "STOCKAGE");
                    for ligne in self.bilan_import.as_deref().unwrap_or("").lines() {
                        cx.note(&mut b, ligne.trim());
                    }
                    for (f, e) in &c.refus {
                        cx.note(&mut b, &format!("Refusé : {f} : {e}"));
                    }
                }
                relire = cx.section_lien(&mut b, RELIRE, "BRIQUES", "Relire");
                creer = cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 0), &["Nouvelle brique"]).is_some();
                if let Some(x) = &self.avis_catalogue {
                    cx.note(&mut b, x);
                }
                // Le filtre par tags (4.70), repliable : les briques qui portent
                // tous les tags choisis
                let tous = compte_tags(c.briques(), &self.filtre_tags);
                if !tous.is_empty() {
                    let total = c.briques().len();
                    let vues = c.briques().iter().filter(|br| garde_tags(&self.filtre_tags, br)).count();
                    let reste = if self.filtre_tags.is_empty() { format!(" · {} tags", tous.len()) } else { format!(" : {} · {vues} briques sur {total}", self.filtre_tags.join(" · ")) };
                    if cx.note_depliable(&mut b, FILTRE_REPLI, self.filtre_ouvert, "filtre par tags", &reste, false, &[]) {
                        self.filtre_ouvert = !self.filtre_ouvert;
                    }
                    if self.filtre_ouvert {
                        let choisi = |t: &str| self.filtre_tags.iter().any(|x| x.to_lowercase() == t.to_lowercase());
                        let l: Vec<String> = std::iter::once(if self.filtre_tags.is_empty() { "[toutes]".to_string() } else { "toutes".to_string() })
                            .chain(tous.iter().map(|(t, n)| if choisi(t) { format!("[{t} {n}]") } else { format!("{t} {n}") }))
                            .collect();
                        if let Some(k) = cx.choix(&mut b, FILTRE_TAGS, &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            if k == 0 {
                                self.filtre_tags.clear();
                            } else {
                                let t = &tous[k - 1].0;
                                match self.filtre_tags.iter().position(|x| x.to_lowercase() == t.to_lowercase()) {
                                    Some(j) => {
                                        self.filtre_tags.remove(j);
                                    }
                                    None => self.filtre_tags.push(t.clone()),
                                }
                            }
                        }
                    }
                }
                if !self.import_fichiers.is_empty() {
                    geste_import = self.panneau_import(cx, &mut b);
                }
                // L'arbre des familles (7.40) : des branches repliables, puis les
                // briques, celles d'une même série sur une rangée
                let choisie_id = self.brique_choisie().cloned();
                // Une brique nouvellement choisie déplie ses branches, une fois
                if choisie_id != self.branches_de {
                    if let Some(br) = choisie_id.as_ref().and_then(|id| c.briques().iter().find(|b| &b.id == id)) {
                        let mut p = String::new();
                        let ch = if br.famille.is_empty() { NON_CLASSEES } else { br.famille.as_str() };
                        for s in ch.split('/') {
                            if !p.is_empty() {
                                p.push('/');
                            }
                            p += s;
                            self.branches_ouvertes.insert(p.clone());
                        }
                    }
                    self.branches_de = choisie_id.clone();
                }
                // Hors du filtre : cachée, sauf la brique choisie ; un filtre déplie tout
                let vues: Vec<usize> = (0..c.briques().len()).filter(|&i| choisie_id.as_ref() == Some(&c.briques()[i].id) || garde_tags(&self.filtre_tags, &c.briques()[i])).collect();
                let filtre = !self.filtre_tags.is_empty();
                let rangees = arbre_catalogue(c.briques(), &vues, &|p: &str| filtre || self.branches_ouvertes.contains(p));
                let mut basculer: Option<String> = None;
                let (x0, w0) = (b.x, b.w);
                let retrait = 16.0 * cx.dp;
                for r in &rangees {
                    let mut detail = None;
                    let prof = match r {
                        RangCatalogue::Branche(_, p, ..) | RangCatalogue::Seule(_, p) | RangCatalogue::Serie(_, _, p) => *p as f32,
                    };
                    (b.x, b.w) = (x0 + prof * retrait, w0 - prof * retrait);
                    match r {
                        RangCatalogue::Branche(p, _, n, ouvert) => {
                            let titre = p.rsplit('/').next().unwrap_or(p);
                            if cx.branche(&mut b, sub_id(BRANCHES, id(p) as usize), titre, &n.to_string(), *ouvert) {
                                basculer = Some(p.clone());
                            }
                        }
                        RangCatalogue::Seule(i, _) => {
                            let br = &c.briques()[*i];
                            let choisie = choisie_id.as_ref() == Some(&br.id);
                            let info = format!("{} slots", br.slots.iter().map(|s| s.compte()).sum::<usize>());
                            if cx.ligne_double(&mut b, sub_id(LIGNES, *i), &br.nom, Some(self.teinte_brique(br)), &info, choisie) {
                                choix_brique = Some(if choisie { None } else { Some(br.id.clone()) });
                            }
                            if choisie {
                                detail = Some(*i);
                            }
                        }
                        RangCatalogue::Serie(t, m, _) => {
                            cx.titre_serie(&mut b, t);
                            // Ses dimensions, la choisie entre crochets ; deux briques de
                            // même dimension se numérotent
                            let mut dims: Vec<String> = Vec::new();
                            for (k, (i, d)) in m.iter().enumerate() {
                                let avant = m[..k].iter().filter(|x| &x.1 == d).count();
                                let d = if avant > 0 { format!("{d} ({})", avant + 1) } else { d.clone() };
                                if choisie_id.as_ref() == Some(&c.briques()[*i].id) {
                                    detail = Some(*i);
                                    dims.push(format!("[{d}]"));
                                } else {
                                    dims.push(d);
                                }
                            }
                            (b.x, b.w) = (b.x + 10.0 * cx.dp, b.w - 10.0 * cx.dp);
                            if let Some(k) = cx.choix_serres(&mut b, sub_id(SERIES, m[0].0), &dims.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                                let br = &c.briques()[m[k].0];
                                choix_brique = Some(if choisie_id.as_ref() == Some(&br.id) { None } else { Some(br.id.clone()) });
                            }
                            b.y += 4.0 * cx.dp;
                        }
                    }
                    let Some(i) = detail else { continue };
                    let br = &c.briques()[i];
                    if let RangCatalogue::Serie(..) = r {
                        cx.note(&mut b, &br.nom);
                    }
                    if !br.tags.is_empty() {
                        cx.note(&mut b, &format!("Tags : {}", br.tags.join(" · ")));
                    }
                    if !br.forme.is_empty() && br.forme != br.nom {
                        cx.note(&mut b, &format!("Forme : {}", br.forme));
                    }
                    let mut types: Vec<(&str, usize)> = Vec::new();
                    for s in &br.slots {
                        match types.iter_mut().find(|t| t.0 == s.type_id) {
                            Some(t) => t.1 += s.compte(),
                            None => types.push((s.type_id.as_str(), s.compte())),
                        }
                    }
                    let types: Vec<String> = types.iter().map(|(t, n)| format!("{n} × {}", c.nom_type(t))).collect();
                    cx.note(&mut b, &format!("Slots : {}", if types.is_empty() { "aucun".into() } else { types.join(", ") }));
                    if let Some(a) = &br.csg {
                        let compte: Vec<String> = a.compte().iter().map(|(g, n)| format!("{n} {g}")).collect();
                        cx.note(&mut b, &format!("CSG : {} étapes ({})", a.etapes.len(), compte.join(", ")));
                    }
                    // Le rendu et le diagnostic de chaque niveau de détail
                    let (notes, lignes) = self.lignes_diagnostics(br, self.rendus.get(&cle(br)).cloned(), true);
                    for x in &notes {
                        cx.note(&mut b, x);
                    }
                    if let Some(k) = dessiner_diagnostics(cx, &mut b, sub_id(DEPLIER_DIAGNOSTIC, i), &lignes, &self.deplies) {
                        if !self.deplies.remove(&k) {
                            self.deplies.insert(k);
                        }
                    }
                    if br.csg.is_some() {
                        // Les niveaux en cache, diagnostiqués sans anomalie, s'exportent en
                        // OBJ, vers la rubrique d'import
                        let prets: Vec<usize> = (0..csg::NIVEAUX).filter(|n| matches!(self.entete_lod(br, *n), Some((_, Some(d))) if d.anomalies() == 0)).collect();
                        if !prets.is_empty() {
                            cx.note(&mut b, "Exporter en OBJ (vers Briques/import) :");
                            let l: Vec<String> = prets.iter().map(|n| format!("niveau {n}")).collect();
                            if let Some(j) = cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 2), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                                exporter_lod = Some((br.id.clone(), prets[j]));
                            }
                        }
                    }
                    // La corbeille, après confirmation
                    if self.jeter.as_deref() == Some(br.id.as_str()) {
                        let n = c.constructions.iter().filter(|k| k.instances.iter().any(|i| i.brique == br.id)).count();
                        let usage = match n {
                            0 => String::new(),
                            1 => " Une construction l'utilise : elle garde sa propre copie.".into(),
                            n => format!(" {n} constructions l'utilisent : elles gardent leur propre copie."),
                        };
                        cx.note(&mut b, &format!("La brique va dans Briques/corbeille.{usage}"));
                        match cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 1), &["Confirmer la suppression", "Garder"]) {
                            Some(0) => jeter_brique = Some(br.id.clone()),
                            Some(_) => self.jeter = None,
                            None => {}
                        }
                    } else if cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 1), &["Supprimer la brique"]).is_some() {
                        self.jeter = Some(br.id.clone());
                    }
                }
                (b.x, b.w) = (x0, w0);
                if let Some(p) = basculer {
                    if !self.branches_ouvertes.remove(&p) {
                        self.branches_ouvertes.insert(p);
                    }
                }
                if !c.sans_csg.is_empty() {
                    cx.section(&mut b, "MISES DE CÔTÉ, SANS CSG");
                    let noms: Vec<&str> = c.sans_csg.iter().map(|x| x.nom.as_str()).collect();
                    cx.note(&mut b, &noms.join(", "));
                }
            }
            Panneau::Meca => {
                relire = cx.section_lien(&mut b, RELIRE, "MÉCA", "Relire");
                geste_meca = self.contenu_meca(cx, &mut b, &c, &mut nouvelle);
            }
            Panneau::Constructions | Panneau::Interface | Panneau::Aspects | Panneau::Profils => {
                // L'assemblage en cours du verse de la cellule active
                let actif = self.cellules.get(&self.active).map(|c| c.verse);
                // (un assemblage libre de plusieurs briques, ou la modification d'une
                // construction)
                if let Some((vi, v)) = actif.and_then(|vi| Some((vi, self.verses.get(vi)?))).filter(|(_, v)| v.brouillon || (v.libre() && v.instances().len() > 1)) {
                    cx.section(&mut b, "ASSEMBLAGE EN COURS");
                    let n = v.instances().len();
                    let origine = v.origine.as_ref().filter(|_| v.brouillon).and_then(|o| c.constructions.iter().find(|k| &k.id == o));
                    match origine {
                        Some(o) => {
                            let nom_k = v.assemblage.nom.clone();
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |j| sub_id(CHAMPS_CONSTRUCTION, j), "nom", vec![(Champ::NomAssemblage, nom_k)], vi, "assemblage");
                    cx.note(&mut b, &format!("« {} » : {}, d'après la construction « {} », gardé dans l'espace de travail jusqu'à son enregistrement.", v.nom, briques(n, false), o.nom));
                            match cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 3), &["Enregistrer", "Enregistrer comme nouvelle construction"]) {
                                Some(0) => enregistrer_assemblage = Some((vi, true)),
                                Some(_) => enregistrer_assemblage = Some((vi, false)),
                                None => {}
                            }
                        }
                        None => {
                            cx.note(&mut b, &format!("« {} » : {}, gardé dans l'espace de travail jusqu'à son enregistrement.", v.nom, briques(n, false)));
                            if cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 3), &["Enregistrer comme construction"]).is_some() {
                                enregistrer_assemblage = Some((vi, false));
                            }
                        }
                    }
                }
                if let Some(x) = &self.avis_assemblage {
                    cx.note(&mut b, x);
                }
                relire = cx.section_lien(&mut b, RELIRE, "CONSTRUCTIONS", "Relire");
                if c.constructions.is_empty() {
                    cx.note(&mut b, "Aucune construction dans Briques/constructions : enregistre un assemblage pour en créer une, ou installe les exemples.");
                } else {
                    cx.note(&mut b, "Toucher une construction l'ouvre dans un nouveau verse, montré par la cellule active.");
                }
                // Le scooter tout-terrain : ses briques, profils, réseaux et aspects,
                // sans toucher aux fichiers déjà là
                if cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 4), &["Installer les exemples"]).is_some() {
                    installer = true;
                }
                if let Some(x) = &self.avis_catalogue {
                    cx.note(&mut b, x);
                }
                let montree = self.verse_de(self.active).map(|v| v.assemblage.id.clone()).filter(|id| !id.is_empty());
                for (i, k) in c.constructions.iter().enumerate() {
                    let est = montree.as_ref() == Some(&k.id);
                    if cx.ligne_double(&mut b, sub_id(LIGNES, 400 + i), &k.nom, None, &briques(k.instances.len(), false), est) {
                        importer = Some(i);
                    }
                    if !est {
                        continue;
                    }
                    rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |j| sub_id(CHAMPS_CONSTRUCTION, 10 + j), "nom", vec![(Champ::NomConstruction, k.nom.clone())], 0, &k.id);
                    cx.note(&mut b, &format!("{} · {}", k.id, k.modifiee));
                    cx.note(&mut b, &format!("{} types de briques, {} types de slots, {} liaisons", k.briques.len(), k.types.len(), k.liaisons.len()));
                    if self.jeter.as_deref() == Some(k.id.as_str()) {
                        cx.note(&mut b, "La construction va dans Briques/corbeille ; les verses qui la montrent se vident.");
                        match cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 2), &["Confirmer la suppression", "Garder"]) {
                            Some(0) => jeter_construction = Some(k.id.clone()),
                            Some(_) => self.jeter = None,
                            None => {}
                        }
                    } else if cx.liens(&mut b, sub_id(GESTES_CATALOGUE, 2), &["Supprimer la construction"]).is_some() {
                        self.jeter = Some(k.id.clone());
                    }
                }
            }
        }
        cx.body_end(b, &mut self.scrolls);
        self.catalogue = Some(c);
        if let Some(b) = choix_brique {
            self.choisir(b);
        }
        if let Some((id, n)) = exporter_lod {
            self.avis_catalogue = Some(self.exporter_lod(&id, n).unwrap_or_else(|e| format!("Export : {e}")));
        }
        if creer {
            self.avis_catalogue = Some(self.nouvelle_brique().unwrap_or_else(|e| e));
        }
        if installer {
            self.avis_catalogue = Some(self.installer_exemples().unwrap_or_else(|e| e));
        }
        if let Some(id) = jeter_brique {
            self.avis_catalogue = Some(self.jeter_brique(&id).unwrap_or_else(|e| e));
        }
        if let Some(id) = jeter_construction {
            self.avis_catalogue = Some(self.jeter_construction(&id).unwrap_or_else(|e| e));
        }
        if let Some((vi, sur_elle)) = enregistrer_assemblage {
            self.avis_assemblage = Some(self.enregistrer_assemblage(vi, sur_elle).unwrap_or_else(|e| e));
        }
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_meca = None;
            self.saisie = Some(n);
        }
        if let Some(g) = geste_meca {
            // Un geste valide d'abord le champ en cours
            if self.valider_saisie() {
                self.saisie = None;
                self.avis_meca = None;
                if let Err(x) = self.geste_meca(g) {
                    self.avis_meca = Some(x);
                }
            }
        }
        if relire {
            // Relire à la demande : les fichiers ont pu être modifiés à la main
            self.rendus.clear();
            self.relire();
        }
        if let Some(g) = geste_import {
            let a = self.import_analyse.as_ref();
            let (echelle, origine) = a.map_or((1.0, crate::import::Origine::TelleQuelle), |a| (a.echelle, a.origine));
            let fichier = a.map(|a| a.fichier.clone()).unwrap_or_default();
            let analyse = !matches!(g, GesteImport::Ajouter(_));
            let r = match g {
                GesteImport::Fichier(f) if f == fichier => {
                    self.import_analyse = None;
                    Ok(String::new())
                }
                GesteImport::Fichier(f) => self.analyser_import(&f, echelle, origine),
                GesteImport::Echelle(e) => self.analyser_import(&fichier, e, origine),
                GesteImport::Origine(o) => self.analyser_import(&fichier, echelle, o),
                GesteImport::Ajouter(nouvelle) => self.importer_maillage(nouvelle),
            };
            self.avis_catalogue = match r {
                // Le rapport d'une analyse est dans la rubrique
                Ok(_) if analyse => None,
                Ok(m) => Some(m),
                Err(e) => Some(format!("Import : {e}")),
            };
        }
        if let Some(i) = importer {
            if let Err(e) = self.ouvrir(i) {
                crate::android::log(&format!("ouvrir : {e}"));
            }
        }
    }

    /// Le panneau Interface : l'apparence et le clavier, appliqués dès l'image suivante
    /// et enregistrés dans le fichier des réglages ; l'état de l'accès aux fichiers.
    /// Les briques du catalogue qui utilisent l'aspect `id` (leur nom), celles
    /// mises de côté sans CSG comprises.
    fn usages_aspect(&self, id: &str) -> Vec<String> {
        let Some(c) = self.catalogue.as_ref() else { return Vec::new() };
        c.briques.iter().chain(&c.sans_csg).filter(|b| b.aspect == id || b.csg.as_ref().is_some_and(|a| a.etapes.iter().any(|e| e.aspect == id))).map(|b| b.nom.clone()).collect()
    }

    /// Enregistre l'aspect `a` et le met dans le catalogue ; les rendus se refont
    /// avec ses teintes (le cache des niveaux de détail ne garde que son id).
    fn garder_aspect(&mut self, a: crate::modele::Aspect) -> Result<(), String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).enregistrer_aspect(&a)?;
        let c = self.catalogue.as_mut().ok_or("catalogue non lu")?;
        match c.aspects.iter_mut().find(|x| x.id == a.id) {
            Some(x) => *x = a,
            None => c.aspects.push(a),
        }
        self.reteindre();
        Ok(())
    }

    /// Un nouvel aspect, gris et satiné, choisi aussitôt ; renvoie son id.
    fn nouvel_aspect(&mut self) -> Result<String, String> {
        let id = format!("as-{}", base36(maintenant_ms()));
        let n = self.catalogue.as_ref().map_or(0, |c| c.aspects.len()) + 1;
        self.garder_aspect(crate::modele::Aspect { id: id.clone(), nom: format!("aspect {n}"), couleur: [0x9a, 0x9a, 0x9a, 255], brillance: 0.3 })?;
        self.aspect_choisi = Some(id.clone());
        self.jeter_aspect = false;
        Ok(id)
    }

    /// Change un réglage de l'aspect `id` (0 : nom, 1 : couleur `#rrggbb`, 2 :
    /// brillance de 0 à 1).
    fn modifier_aspect(&mut self, id: &str, j: usize, texte: &str) -> Result<(), String> {
        let mut a = self.catalogue.as_ref().and_then(|c| c.aspect(id)).cloned().ok_or(format!("aspect inconnu : {id}"))?;
        let t = texte.trim();
        match j {
            0 if t.is_empty() => return Err("un aspect a besoin d'un nom".into()),
            0 => a.nom = t.into(),
            1 => a.couleur = crate::modele::couleur_stricte(t).ok_or(format!("« {t} » : une couleur s'écrit #rrggbb"))?,
            _ => {
                let x: f64 = t.replace(',', ".").parse().map_err(|_| format!("« {t} » n'est pas un nombre"))?;
                if !(0.0..=1.0).contains(&x) {
                    return Err("la brillance va de 0 (mat) à 1 (poli)".into());
                }
                a.brillance = x;
            }
        }
        self.garder_aspect(a)
    }

    /// Met l'aspect `id` à la corbeille ; les faces qui le portaient deviennent
    /// neutres (la couleur de leur brique).
    fn supprimer_aspect(&mut self, id: &str) -> Result<String, String> {
        let nom = self.catalogue.as_ref().and_then(|c| c.aspect(id)).map(|a| a.nom.clone()).ok_or(format!("aspect inconnu : {id}"))?;
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_aspect(id)?;
        if let Some(c) = self.catalogue.as_mut() {
            c.aspects.retain(|a| a.id != id);
        }
        if self.aspect_choisi.as_deref() == Some(id) {
            self.aspect_choisi = None;
        }
        self.jeter_aspect = false;
        self.reteindre();
        Ok(format!("« {nom} » mis à la corbeille ({})", dest.display()))
    }

    /// Les pastilles et l'éditeur de couleur de l'aspect `id` : une pastille lui
    /// donne sa couleur et ouvre l'éditeur (un second toucher le referme) ; « + »
    /// l'ouvre pour un ajout ; Valider remplace la pastille (ou ajoute la
    /// couleur) et l'applique ; Supprimer retire la pastille (ou abandonne l'ajout).
    fn geste_couleur(&mut self, id: &str, g: GesteCouleur) -> Result<(), String> {
        let mut palette = self.catalogue.as_ref().map(|c| c.palette.clone()).ok_or("catalogue non lu")?;
        let actuelle = self.catalogue.as_ref().and_then(|c| c.aspect(id)).map(|a| a.couleur).ok_or(format!("aspect inconnu : {id}"))?;
        let meme = |r: Option<usize>| self.edition_couleur.as_ref().is_some_and(|e| e.aspect == id && e.rang == r);
        let ouvrir = |rang: Option<usize>, c: Color| EditionCouleur { aspect: id.to_string(), rang, depart: c, tsl: crate::modele::tsl(c) };
        match g {
            GesteCouleur::Pastille(k) => {
                let c = *palette.get(k).ok_or(format!("pas de pastille {k}"))?;
                self.edition_couleur = if meme(Some(k)) { None } else { Some(ouvrir(Some(k), c)) };
                if c != actuelle {
                    self.modifier_aspect(id, 1, &stock::couleur(c))?;
                }
                return Ok(());
            }
            GesteCouleur::Plus => {
                self.edition_couleur = if meme(None) { None } else { Some(ouvrir(None, actuelle)) };
                return Ok(());
            }
            GesteCouleur::Valider | GesteCouleur::Supprimer => {}
        }
        let e = self.edition_couleur.take().filter(|e| e.aspect == id).ok_or("l'éditeur de couleur n'est pas ouvert")?;
        let nouvelle = crate::modele::de_tsl(e.tsl);
        match (g, e.rang) {
            (GesteCouleur::Valider, Some(k)) if k < palette.len() => palette[k] = nouvelle,
            (GesteCouleur::Valider, _) => {
                if !palette.contains(&nouvelle) {
                    palette.push(nouvelle);
                }
            }
            (_, Some(k)) if k < palette.len() => {
                palette.remove(k);
            }
            _ => return Ok(()),
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).ecrire_palette(&palette)?;
        if let Some(c) = self.catalogue.as_mut() {
            c.palette = palette;
        }
        if matches!(g, GesteCouleur::Valider) && nouvelle != actuelle {
            self.modifier_aspect(id, 1, &stock::couleur(nouvelle))?;
        }
        Ok(())
    }

    /// Le panneau Aspects : la liste des aspects, et les réglages de celui choisi.
    fn panneau_aspects(&mut self, cx: &mut Cx, onglets: Rect, corps: Rect) {
        let texte = cx.couleurs().texte;
        cx.text_at(onglets.x, onglets.cy(), "Aspects", 15.0, texte);
        let mut b = cx.body(PANNEAU_ASPECTS, corps, &self.scrolls);
        let aspects: Vec<crate::modele::Aspect> = self.catalogue.as_ref().map(|c| c.aspects.clone()).unwrap_or_default();
        let nouveau = cx.section_lien(&mut b, sub_id(PANNEAU_ASPECTS, 1), "ASPECTS", "Nouveau");
        if let Some(x) = &self.avis_aspects {
            cx.note(&mut b, x);
        }
        if aspects.is_empty() {
            cx.note(&mut b, "Aucun aspect : « Nouveau » en crée un.");
        }
        let mut choix: Option<Option<String>> = None;
        let mut nouvelle: Option<Saisie> = None;
        // (réglage, valeur) choisi d'un toucher : 1 couleur, 2 brillance
        let mut reglage: Option<(usize, String)> = None;
        let mut jeter: Option<bool> = None;
        let mut geste_couleur: Option<GesteCouleur> = None;
        for (i, a) in aspects.iter().enumerate() {
            let est = self.aspect_choisi.as_deref() == Some(a.id.as_str());
            let usages = self.usages_aspect(&a.id);
            let info = format!("{} · {}", fr(a.brillance), match usages.len() {
                0 => "inutilisé".to_string(),
                1 => "1 brique".to_string(),
                n => format!("{n} briques"),
            });
            if cx.ligne_double(&mut b, sub_id(PANNEAU_ASPECTS, 100 + i), &a.nom, Some(a.couleur), &info, est) {
                choix = Some(if est { None } else { Some(a.id.clone()) });
            }
            if !est {
                continue;
            }
            let valeurs = [a.nom.clone(), stock::couleur(a.couleur), fr(a.brillance)];
            for (j, (libelle, v)) in ["nom", "couleur", "brillance"].into_iter().zip(valeurs).enumerate() {
                rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |k| sub_id(CHAMPS_ASPECT, j * 4 + k), libelle, vec![(Champ::Aspect(j), v)], 0, &a.id);
            }
            let palette = self.catalogue.as_ref().map(|c| c.palette.clone()).unwrap_or_default();
            let ouverte = self.edition_couleur.as_ref().filter(|e| e.aspect == a.id).map(|e| e.rang.unwrap_or(palette.len()));
            let k = ouverte.or_else(|| palette.iter().position(|c| *c == a.couleur));
            if let Some(k) = cx.pastilles(&mut b, sub_id(PANNEAU_ASPECTS, 2), &palette, k, true) {
                geste_couleur = Some(if k == palette.len() { GesteCouleur::Plus } else { GesteCouleur::Pastille(k) });
            }
            if let Some(e) = self.edition_couleur.as_mut().filter(|e| e.aspect == a.id) {
                let dp = cx.dp;
                let shown = format!("{:.0}°", e.tsl[0]);
                cx.slider(&mut b, sub_id(PANNEAU_ASPECTS, 10), "Teinte", &shown, &mut e.tsl[0], 0.0, 360.0);
                let shown = format!("{:.0} %", e.tsl[1] * 100.0);
                cx.slider(&mut b, sub_id(PANNEAU_ASPECTS, 11), "Saturation", &shown, &mut e.tsl[1], 0.0, 1.0);
                let shown = format!("{:.0} %", e.tsl[2] * 100.0);
                cx.slider(&mut b, sub_id(PANNEAU_ASPECTS, 12), "Luminosité", &shown, &mut e.tsl[2], 0.0, 1.0);
                // L'aperçu : la couleur de départ, puis la nouvelle
                let r = Rect::new(b.x + 8.0 * dp, b.y + 6.0 * dp, b.w - 16.0 * dp, 40.0 * dp);
                let moitie = (r.w - 6.0 * dp) / 2.0;
                let ligne = cx.couleurs().ligne;
                for (k, c) in [e.depart, crate::modele::de_tsl(e.tsl)].into_iter().enumerate() {
                    let q = Rect::new(r.x + k as f32 * (moitie + 6.0 * dp), r.y, moitie, r.h);
                    cx.dl.rrect(q.inset(-1.0 * dp), 7.0 * dp, ligne);
                    cx.dl.rrect(q, 6.0 * dp, c);
                }
                b.y = r.y + r.h + 6.0 * dp;
                cx.note(&mut b, &format!("{} → {}", stock::couleur(e.depart), stock::couleur(crate::modele::de_tsl(e.tsl))));
                match cx.liens(&mut b, sub_id(PANNEAU_ASPECTS, 6), &["Valider", "Supprimer"]) {
                    Some(0) => geste_couleur = Some(GesteCouleur::Valider),
                    Some(_) => geste_couleur = Some(GesteCouleur::Supprimer),
                    None => {}
                }
            }
            let niveaux = [("mat", 0.0), ("satiné", 0.3), ("brillant", 0.6), ("poli", 0.9)];
            let l: Vec<String> = niveaux.iter().map(|(n, x)| if (a.brillance - x).abs() < 1e-9 { format!("[{n}]") } else { n.to_string() }).collect();
            if let Some(k) = cx.choix(&mut b, sub_id(PANNEAU_ASPECTS, 3), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                reglage = Some((2, niveaux[k].1.to_string()));
            }
            cx.note(&mut b, &match usages.len() {
                0 => "Aucune brique du catalogue ne l'utilise.".to_string(),
                n if n <= 4 => format!("Utilisé par : {}.", usages.join(", ")),
                n => format!("Utilisé par {n} briques, dont {}.", usages[..3].join(", ")),
            });
            if self.jeter_aspect {
                cx.note(&mut b, &if usages.is_empty() { "Mettre cet aspect à la corbeille ?".to_string() } else { format!("Les faces qui le portent dans {} brique{} deviendront neutres (couleur de la brique), jusqu'à ce qu'il revienne de la corbeille.", usages.len(), if usages.len() > 1 { "s" } else { "" }) });
                match cx.liens(&mut b, sub_id(PANNEAU_ASPECTS, 4), &["Confirmer la suppression", "Fermer"]) {
                    Some(0) => jeter = Some(true),
                    Some(_) => jeter = Some(false),
                    None => {}
                }
            } else if cx.liens(&mut b, sub_id(PANNEAU_ASPECTS, 5), &["Supprimer l'aspect"]).is_some() {
                self.jeter_aspect = true;
            }
        }
        cx.body_end(b, &mut self.scrolls);
        if nouveau {
            match self.nouvel_aspect() {
                Ok(_) => self.avis_aspects = None,
                Err(x) => self.avis_aspects = Some(x),
            }
        }
        if let Some(c) = choix {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.aspect_choisi = c;
            self.jeter_aspect = false;
            self.avis_aspects = None;
            self.edition_couleur = None;
        }
        if let (Some(g), Some(id)) = (geste_couleur, self.aspect_choisi.clone()) {
            self.avis_aspects = self.geste_couleur(&id, g).err();
        }
        if let (Some((j, v)), Some(id)) = (reglage, self.aspect_choisi.clone()) {
            self.avis_aspects = self.modifier_aspect(&id, j, &v).err();
        }
        match (jeter, self.aspect_choisi.clone()) {
            (Some(true), Some(id)) => self.avis_aspects = Some(self.supprimer_aspect(&id).unwrap_or_else(|x| x)),
            (Some(false), _) => self.jeter_aspect = false,
            _ => {}
        }
        // Un autre champ prend le focus : le précédent est validé d'abord
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_aspects = None;
            self.saisie = Some(n);
        }
    }

    fn interface(&mut self, cx: &mut Cx, onglets: Rect, corps: Rect) {
        cx.clip(Some(onglets));
        self.onglet_interface = cx.tabs(id("onglets-interface"), onglets.x, onglets.y, &["Apparence", "Clavier", "Système"], self.onglet_interface);
        cx.clip(None);
        let scroll = sub_id(id("corps-interface"), self.onglet_interface);
        let mut b = cx.body(scroll, corps, &self.scrolls);
        match self.onglet_interface {
            0 => {
                let t = &mut self.theme;
                cx.section(&mut b, "COMMANDES");
                let shown = format!("{:.0} dp", t.commande);
                cx.slider(&mut b, sub_id(scroll, 0), "Taille des commandes", &shown, &mut t.commande, 36.0, 64.0);
                t.commande = t.commande.round();
                let shown = format!("{:.0} %", t.arrondi * 100.0);
                cx.slider(&mut b, sub_id(scroll, 1), "Arrondi", &shown, &mut t.arrondi, 0.0, 1.0);
                let shown = if t.marge < 0.5 { "aplati".to_string() } else { format!("{:.0} dp", t.marge) };
                cx.slider(&mut b, sub_id(scroll, 2), "Marges", &shown, &mut t.marge, 0.0, 20.0);
                t.marge = t.marge.round();
                let shown = format!("{:.0} dp", t.padding);
                cx.slider(&mut b, sub_id(scroll, 3), "Padding", &shown, &mut t.padding, 4.0, 24.0);
                t.padding = t.padding.round();
                cx.section(&mut b, "LECTURE");
                let shown = format!("{:.0} %", t.texte * 100.0);
                cx.slider(&mut b, sub_id(scroll, 4), "Taille du texte", &shown, &mut t.texte, 0.85, 1.3);
                t.texte = (t.texte * 20.0).round() / 20.0;
                let shown = format!("{:.0} dp", t.ligne);
                cx.slider(&mut b, sub_id(scroll, 5), "Hauteur des lignes", &shown, &mut t.ligne, 40.0, 64.0);
                t.ligne = t.ligne.round();
                cx.section(&mut b, "COULEURS");
                cx.toggle(&mut b, sub_id(scroll, 6), "Thème sombre", &mut t.sombre);
                for (i, (nom, clair, fonce)) in ACCENTS.iter().enumerate() {
                    let teinte = if t.sombre { *fonce } else { *clair };
                    if cx.row(&mut b, sub_id(scroll, 10 + i), nom, Some(teinte), i == t.accent) {
                        t.accent = i;
                    }
                }
                if cx.button(&mut b, sub_id(scroll, 7), "Rétablir l'apparence") {
                    *t = Theme::default();
                }
            }
            1 => {
                let c = &mut self.clavier.reglages;
                cx.section(&mut b, "DISPOSITION");
                for (i, disp) in Disposition::TOUTES.iter().enumerate() {
                    if cx.row(&mut b, sub_id(scroll, 20 + i), disp.nom(), None, *disp == c.disposition) {
                        c.disposition = *disp;
                    }
                }
                cx.section(&mut b, "TOUCHES");
                let shown = format!("{:.0} dp", c.touche);
                cx.slider(&mut b, sub_id(scroll, 0), "Hauteur des touches", &shown, &mut c.touche, 40.0, 64.0);
                c.touche = c.touche.round();
                let shown = format!("{:.0} ms", c.appui_long * 1000.0);
                cx.slider(&mut b, sub_id(scroll, 1), "Appui long (variantes)", &shown, &mut c.appui_long, 0.2, 0.8);
                c.appui_long = (c.appui_long * 100.0).round() / 100.0;
                cx.toggle(&mut b, sub_id(scroll, 2), "Aperçu des touches", &mut c.apercu);
                cx.toggle(&mut b, sub_id(scroll, 3), "Clavier flottant", &mut c.flottant);
                cx.section(&mut b, "ESSAI");
                clavier::champ(cx, &mut b, ESSAI, "Essayer le clavier…", &mut self.essai, &mut self.clavier);
            }
            _ => {
                cx.section(&mut b, "ACCÈS AUX FICHIERS");
                let acces = if self.acces {
                    "Accordé : l'application lit et écrit dans tout le stockage partagé."
                } else {
                    "Non accordé : Android le demande au lancement. En attendant, les réglages restent dans le dossier de l'application."
                };
                cx.paragraph(&mut b, acces);
                if let Some(r) = &self.racine {
                    cx.paragraph(&mut b, &format!("Racine du stockage : {}", r.display()));
                }
                cx.section(&mut b, "RÉGLAGES");
                let ou = match &self.fichier_reglages {
                    Some(f) => format!("Enregistrés dans {f}, un fichier texte qu'on peut modifier à la main."),
                    None => "Ces réglages ne sont pas enregistrés.".to_string(),
                };
                cx.paragraph(&mut b, &ou);
                cx.section(&mut b, "PILOTAGE");
                cx.paragraph(&mut b, "Laisser une autre application (Debian, par Termux) piloter celle-ci par le bus d'Android : toucher l'écran, ouvrir les panneaux, faire des captures. Chaque commande doit porter le jeton écrit dans pilote/jeton, à côté des réglages, tiré au hasard à chaque armement. Désarmé à chaque lancement, sauf si son armement est mémorisé.");
                let mut arme = crate::pilote::arme();
                cx.toggle(&mut b, sub_id(scroll, 40), "Piloter depuis Debian", &mut arme);
                if arme != crate::pilote::arme() {
                    if let Err(e) = crate::pilote::armer(arme, self.dossier.as_deref()) {
                        crate::android::log(&format!("pilotage : {e}"));
                    }
                }
                cx.toggle(&mut b, sub_id(scroll, 41), "Mémoriser l'armement", &mut self.pilote_memorise);
            }
        }
        cx.body_end(b, &mut self.scrolls);
    }

    /// Poignées de redimensionnement, sur la frontière de chaque panneau ouvert.
    fn poignees(&mut self, cx: &mut Cx, l: &Layout, screen: Rect) {
        let d = cx.dp;
        for (side, key, shown) in [(Side::Start, id("poignee-debut"), self.shell.start.anim), (Side::End, id("poignee-fin"), self.shell.end.anim)] {
            if shown < 1.0 {
                continue;
            }
            let band = self.shell.handle(l, side);
            if let Some(drag) = cx.ui.drag(key, band) {
                self.shell.resize(side, screen, drag.x, drag.y);
            }
            if cx.ui.double_tapped(key) {
                self.shell.reset_size(side, screen);
            }
            let color = if cx.ui.pressed(key) { cx.couleurs().accent } else { [0x6C, 0x6C, 0x80, 140] };
            let (long, thick) = (52.0 * d, 5.0 * d);
            let grip = if l.landscape {
                Rect::new(band.cx() - thick / 2.0, band.cy() - long / 2.0, thick, long)
            } else {
                Rect::new(band.cx() - long / 2.0, band.cy() - thick / 2.0, long, thick)
            };
            cx.dl.rrect(grip, thick / 2.0, color);
        }
    }

    /// Le rendu de la brique choisie, en une ligne.
    fn etat_rendu(&self) -> String {
        match (self.brique_choisie(), self.rendu_choisi()) {
            (None, _) => "aucune brique choisie".into(),
            (Some(_), Some(r)) => r.resume(),
            (Some(_), None) => "calcul en cours".into(),
        }
    }

    /// L'état de l'application, pour la commande `etat` du pilote.
    pub fn decrire(&self) -> String {
        let mut r = String::new();
        for &(p, side, _, titre) in PANNEAUX.iter() {
            let cote = if side == Side::Start { "début" } else { "fin" };
            r += &format!("panneau {} ({cote}) {}\n", titre.to_lowercase(), if self.ouvert(p) { "ouvert" } else { "fermé" });
        }
        r += &format!("cellules {}\n", self.surface.ecrire());
        for (f, mode, _) in self.surface.disposer(Rect::new(0.0, 0.0, 1.0, 1.0)) {
            let v = self.verse_de(f);
            let brique = match v {
                None => "aucune brique".into(),
                Some(Verse { a_charger: Some(id), .. }) => format!("construction {id} introuvable dans le stockage"),
                Some(Verse { edition: Some(e), .. }) => {
                    let etape = e.choisie.as_ref().map_or(String::new(), |c| format!(", étape {c}"));
                    let slot = e.slot.as_ref().map_or(String::new(), |c| format!(", slot {c}"));
                    format!("{} (copie de travail, révision {}{etape}{slot})", e.brique.id, e.revision)
                }
                Some(v) if v.libre() && v.instances().len() <= 1 => v.brique().cloned().unwrap_or("aucune brique".into()),
                Some(v) => format!(
                    "{}{}{}, {}, {} dessinées",
                    if v.libre() { "assemblage libre" } else if v.brouillon { "assemblage en cours " } else { "construction " },
                    v.assemblage.id,
                    v.origine.as_ref().filter(|_| v.brouillon).map_or(String::new(), |o| format!(" (d'après {o})")),
                    briques(v.instances().len(), true),
                    self.objets(v, 0).len()
                ),
            };
            let active = if f == self.active { " (active)" } else { "" };
            let e = self.cellules.get(&f).map_or(Eclairage::Standard, |c| c.eclairage);
            let e = if e == Eclairage::Standard { String::new() } else { format!(", éclairage {}", e.nom()) };
            let verrou = if self.verrouillee(f) { ", verrouillée" } else { "" };
            r += &format!("cellule {f}{active} : {}, {}, {brique}{e}{verrou}\n", MODES.get(mode as usize).map_or("?", |m| m.0), v.map_or("?", |v| v.nom.as_str()));
        }
        r += &format!("verses : {}\n", self.verses.iter().map(|v| v.nom.as_str()).collect::<Vec<_>>().join(", "));
        if let Some(c) = self.cellules.get(&self.active).map(|c| c.cam) {
            r += &format!("vue3d {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}{}\n", c.yaw, c.pitch, c.dist, c.target[0], c.target[1], c.target[2], if c.boule.is_some() { " trackball" } else { "" });
        }
        r += &format!("clavier {}\n", if self.clavier.cible.is_some() { "ouvert" } else { "fermé" });
        r += &format!("catalogue brique {}\n", self.brique_choisie().map_or("aucune", |b| b.as_str()));
        if let Some(x) = &self.meca_copie {
            r += &format!("méca : copie de travail, {} modifications\n", x.revision);
        }
        r += &format!("rendu {}\n", self.etat_rendu());
        r
    }

    /// Les commandes du pilote propres à l'application (après ping, etat, capture,
    /// toucher, glisser) : `None` si la commande n'est pas d'ici. Une application tirée
    /// du modèle y ajoute les siennes, et les nomme dans `COMMANDES`.
    pub fn piloter(&mut self, m: &[String]) -> Option<Result<String, String>> {
        let nombre = |i: usize| -> Result<f32, String> { m.get(i).and_then(|v| v.parse().ok()).ok_or(format!("argument {i} manquant ou illisible")) };
        Some(match m[0].as_str() {
            "panneau" => (|| {
                let nom = m.get(1).ok_or("panneau <nom> [oui|non]")?;
                let &(p, ..) = PANNEAUX.iter().find(|e| simple(e.3) == simple(nom) || simple(e.3).split(|c: char| !c.is_alphanumeric()).next() == Some(simple(nom).as_str())).ok_or(format!("panneau inconnu : {nom}"))?;
                let voulu = match m.get(2).map(|s| s.as_str()) {
                    None => !self.ouvert(p),
                    Some("oui") => true,
                    Some("non") => false,
                    Some(v) => return Err(format!("« {v} » : oui ou non")),
                };
                if voulu != self.ouvert(p) {
                    self.basculer(p);
                }
                Ok(format!("panneau {nom} {}", if voulu { "ouvert" } else { "fermé" }))
            })(),
            "vue3d" => (|| {
                let c = &mut self.cellules.get_mut(&self.active).ok_or("pas de cellule active")?.cam;
                if m.len() > 1 {
                    let v: Vec<f32> = (1..7).map(nombre).collect::<Result<_, _>>()?;
                    c.poser(Camera { yaw: v[0], pitch: v[1].clamp(-1.5, 1.5), dist: v[2].clamp(DIST.0, DIST.1), target: [v[3], v[4], v[5]], boule: None });
                }
                Ok(format!("vue3d {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}{}", c.yaw, c.pitch, c.dist, c.target[0], c.target[1], c.target[2], if c.boule.is_some() { " trackball" } else { "" }))
            })(),
            "trackball" => (|| {
                let c = &mut self.cellules.get_mut(&self.active).ok_or("pas de cellule active")?.cam;
                match m.get(1).map(String::as_str) {
                    None => {}
                    Some("oui") => c.trackball(true),
                    Some("non") => c.trackball(false),
                    Some("tourner") => {
                        let (dx, dy) = (nombre(2)?, nombre(3)?);
                        c.tourner(dx, dy);
                    }
                    Some(x) => return Err(format!("« {x} » : trackball [oui|non|tourner dx dy]")),
                }
                let (d, h, ar) = c.axes();
                let f = |v: [f32; 3]| format!("{:.3} {:.3} {:.3}", v[0], v[1], v[2]);
                Ok(format!("trackball {} ; droite {} ; haut {} ; arrière {}", if c.boule.is_some() { "oui" } else { "non" }, f(d), f(h), f(ar)))
            })(),
            "recadrer" => {
                self.cadrer(self.active);
                Ok("vue recadrée".into())
            }
            "mode" => (|| {
                if m.len() < 2 {
                    return Err("mode <visualisation|modeleur|etapes|slots|liste des slots|assembleur|graphe|recette|nomenclature>".into());
                }
                let nom = m[1..].join(" ");
                let i = MODES.iter().position(|x| simple(x.0) == simple(&nom)).ok_or(format!("mode inconnu : {nom}"))?;
                self.surface.changer_mode(self.active, i as u32);
                Ok(format!("cellule {} en mode {}", self.active, MODES[i].0))
            })(),
            "lod" => (|| {
                let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
                let b = self.brique_choisie().and_then(|b| self.brique_par_id(b)).ok_or("aucune brique choisie")?;
                let mut s = format!("{}", crate::lod::dossier(&dossier, &b.id).display());
                for n in 0..csg::NIVEAUX {
                    let chemin = crate::lod::chemin(&dossier, &b.id, n);
                    s += &format!("\nniveau {n} : ");
                    s += &match crate::lod::lire(&chemin, &crate::lod::empreinte(b, n)) {
                        Some(lu) => format!("{} triangles ; {}", lu.triangles.len(), lu.diagnostic.map_or("sans diagnostic".into(), |d| d.resume())),
                        None if chemin.exists() => "périmé".into(),
                        None => "absent".into(),
                    };
                }
                if let Some(t) = &self.lod_tache {
                    s += &format!("\nen cours : {}", t.quoi);
                }
                Ok(s)
            })(),
            "etapes" => (|| {
                let e = self.verse_de(self.active).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
                let a = e.brique.csg.as_ref().ok_or("pas d'arbre")?;
                let rendu = self.rendus.get(&e.cle());
                let mut r = format!("{} {} : {} étapes, racine {}\n", e.brique.id, e.brique.nom, a.etapes.len(), a.racine);
                for (n, g) in rangees(a).into_iter().enumerate() {
                    let et = &a.etapes[g.i];
                    let info = rendu.and_then(|r| r.par_etape.iter().find(|x| x.id == et.id));
                    let d = match (info, rendu) {
                        (Some(x), _) => x.diagnostic.resume(),
                        (None, Some(r)) if r.diagnostics_en_cours => "calcul en cours".into(),
                        (None, _) if g.hors => "pas calculée".into(),
                        (None, Some(r)) => match r.ouvertes.get(&et.id) {
                            Some(n) => format!("surface ouverte ({n} triangles)"),
                            None => "vide : aucun volume".into(),
                        },
                        (None, None) => "calcul en cours".into(),
                    };
                    let choisie = if e.choisie.as_ref() == Some(&et.id) { " *" } else { "" };
                    let place = if g.hors { "hors de l'arbre".to_string() } else { format!("niveau {}", g.niveau) };
                    let role = if g.role.is_empty() { String::new() } else { format!("{} ", g.role) };
                    r += &format!("{} {role}{} {}{choisie} ({}, {place}) : {d}\n", n + 1, et.id, et.nom, resume_etape(a, et));
                    if let Some((lo, hi)) = info.and_then(|x| x.boite) {
                        r += &format!("    boîte {}\n", texte_boite(lo, hi));
                    }
                    if let Some((lo, hi)) = info.and_then(|x| x.boite_brique) {
                        r += &format!("    dans la brique {}\n", texte_boite(lo, hi));
                    }
                    let t = transformations(et);
                    if !t.is_empty() {
                        r += &format!("    {t}\n");
                    }
                    if let Some(t) = info.and_then(|x| x.texte_communes()) {
                        r += &format!("    {t}\n");
                    }
                }
                Ok(r)
            })(),
            "valeur" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let etape = self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.choisie.clone()).ok_or("aucune étape choisie dans le verse de la cellule active")?;
                let quoi = m.get(1).ok_or("valeur <nom|paramètre|p.<paramètre de procédure>|deplacer|tourner|echelle> <valeurs>")?.clone();
                let t = match quoi.as_str() {
                    "deplacer" => Some(0),
                    "tourner" => Some(1),
                    "echelle" => Some(2),
                    _ => None,
                };
                match t {
                    Some(t) => {
                        for i in 0..3 {
                            let x = m.get(2 + i).ok_or("trois valeurs : x y z")?;
                            self.modifier(vi, &etape, &Champ::Vecteur(t, i), x)?;
                        }
                    }
                    None if quoi == "nom" => self.modifier(vi, &etape, &Champ::Nom, &m[2..].join(" "))?,
                    None if quoi.starts_with("p.") => self.valeur_etape(vi, &etape, &quoi[2..], &m[2..].join(" "))?,
                    None => self.modifier(vi, &etape, &Champ::Nombre(quoi.clone()), m.get(2).ok_or("valeur manquante")?)?,
                }
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                Ok(format!("{etape} : {quoi} modifié ({} modifications)", e.revision))
            })(),
            "combiner" | "operation" | "echanger" | "renvoi" | "supprimer" | "dupliquer" | "racine" | "nettoyer" => (|| {
                let f = self.active;
                let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule active")?;
                let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
                let a = e.brique.csg.as_ref().ok_or("pas d'arbre")?;
                let id = e.choisie.clone().unwrap_or_default();
                if id.is_empty() && m[0] != "nettoyer" {
                    return Err("aucune étape choisie".to_string());
                }
                let op = |x: &str| -> Result<String, String> {
                    Ok(match x {
                        "union" => "union",
                        "soustraction" => "subtract",
                        "intersection" => "intersect",
                        "exclusion" => "xor",
                        "repetition" => "repeat",
                        _ => return Err(format!("opération inconnue : {x}")),
                    }
                    .into())
                };
                let numero = |x: &str| -> Result<String, String> {
                    let n: usize = x.parse().map_err(|_| format!("numéro d'étape attendu : {x}"))?;
                    rangees(a).get(n.wrapping_sub(1)).map(|g| a.etapes[g.i].id.clone()).ok_or(format!("pas d'étape {n}"))
                };
                let g = match m[0].as_str() {
                    "combiner" => {
                        let o = op(m.get(1).ok_or("combiner <union|soustraction|intersection|exclusion|repetition> [cube|cylindre|cone|sphere|boite|transition|n]")?)?;
                        if o == "repeat" {
                            Geste::Repeter
                        } else {
                            let x = m.get(2).ok_or("l'autre opérande : cube, cylindre, cone, sphere, boite, transition ou un numéro d'étape")?;
                            let autre = match x.as_str() {
                                "cube" => Autre::Primitive("cube".into()),
                                "cylindre" => Autre::Primitive("cylinder".into()),
                                "cone" => Autre::Primitive("cone".into()),
                                "sphere" => Autre::Primitive("sphere".into()),
                                "boite" => Autre::Primitive("roundedBox".into()),
                                "transition" => Autre::Primitive("transition".into()),
                                n => Autre::Etape(numero(n)?),
                            };
                            Geste::Combiner(o, autre)
                        }
                    }
                    "operation" => Geste::Operation(op(m.get(1).ok_or("operation <union|soustraction|intersection|exclusion>")?)?),
                    "echanger" => Geste::Echanger,
                    "renvoi" => Geste::Renvoi(m.get(1).ok_or("renvoi <a|b|src> <n>")?.clone(), numero(m.get(2).ok_or("renvoi <a|b|src> <n>")?)?),
                    "supprimer" => Geste::Supprimer,
                    "dupliquer" => Geste::Dupliquer,
                    "racine" => Geste::Racine,
                    _ => Geste::Nettoyer,
                };
                self.geste(f, vi, id, g)?;
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                let a = e.brique.csg.as_ref().ok_or("pas d'arbre")?;
                let hors = a.etapes.len() - structure::dans_l_arbre(a).len();
                let choisie = e.choisie.as_ref().map_or("aucune".to_string(), |c| format!("{} {}", c, nom_etape(a, c)));
                Ok(format!("{} étapes ({hors} hors de l'arbre), racine {}, étape choisie {choisie}, révision {}", a.etapes.len(), a.racine, e.revision))
            })(),
            "nouvelle-brique" => self.nouvelle_brique(),
            "mesure" | "mesure-outil" | "mesure-viser" | "mesure-rayon" | "mesure-effacer" | "repere" | "reperes" | "repere-oublier" | "repere-appliquer" => self.piloter_metrologie(&m),
            "procedures" | "procedure" | "procedure-valeur" | "procedure-echelle" | "procedure-defauts" | "apercu" => self.piloter_procedures(&m),
            "profils" | "profil" | "profil-nouveau" | "profil-copier" | "profil-corbeille" | "profil-nom" | "profil-ferme" | "profil-point" | "profil-segment" | "profil-noeud" | "profil-supprimer-point" | "profil-pas" | "profil-enregistrer" | "profil-abandonner" | "profil-calques" | "profil-calque" | "profil-calque-opacite" | "profil-calque-place" | "profil-calque-miroir" | "profil-caler" | "profil-vue" | "profil-fond" | "profil-forme" | "profil-insertion" | "profil-retirer-point" | "profil-supprimer-segment" => self.piloter_profils(&m),
            "reseaux" | "reseau" | "reseau-nouveau" | "reseau-copier" | "reseau-corbeille" | "reseau-enregistrer" | "reseau-abandonner" | "reseau-nom" | "reseau-sommet" | "reseau-arete" | "reseau-renommer" | "reseau-cintrage" | "reseau-lisse" | "reseau-fond" | "reseau-section" | "reseau-relier" | "reseau-prolonger" | "reseau-couper" | "reseau-supprimer" | "reseau-pas" | "reseau-ecran" | "reseau-vue" | "reseau-calques" | "reseau-calque" | "reseau-calque-opacite" | "reseau-calque-place" | "reseau-calque-miroir" | "reseau-caler" | "reseau-calque-masquer" => self.piloter_reseaux(&m),
            "bibliotheque-replier" => self.piloter_plis_bibliotheque(&m),
            "maillages" | "maillage" | "maillage-importer" | "maillage-nom" | "maillage-nettoyer" | "maillage-enregistrer" | "maillage-abandonner" | "maillage-copier" | "maillage-exporter" | "maillage-corbeille" | "maillage-brique" | "maillage-symetrie" | "maillage-symetriser" => self.piloter_maillages(&m),
            "aspect-nouveau" => self.nouvel_aspect().map(|id| format!("aspect {id} créé et choisi")),
            "aspect-choisir" => (|| {
                let q = m.get(1..).map(|x| x.join(" ")).unwrap_or_default();
                if q == "aucun" {
                    self.aspect_choisi = None;
                    return Ok("aucun aspect choisi".into());
                }
                let a = self.catalogue.as_ref().and_then(|c| c.aspects.iter().find(|a| a.id == q || a.nom.eq_ignore_ascii_case(&q))).ok_or(format!("aspect inconnu : {q}"))?;
                let id = a.id.clone();
                self.aspect_choisi = Some(id.clone());
                self.jeter_aspect = false;
                Ok(format!("aspect {id} choisi"))
            })(),
            "aspect-nom" | "aspect-couleur" | "aspect-brillance" => (|| {
                let id = self.aspect_choisi.clone().ok_or("aucun aspect choisi (aspect-choisir)")?;
                let j = ["aspect-nom", "aspect-couleur", "aspect-brillance"].iter().position(|x| *x == m[0]).unwrap_or(0);
                self.modifier_aspect(&id, j, &m.get(1..).map(|x| x.join(" ")).unwrap_or_default())?;
                let a = self.catalogue.as_ref().and_then(|c| c.aspect(&id)).ok_or("aspect perdu")?;
                Ok(format!("{} « {} » {} brillance {}", a.id, a.nom, stock::couleur(a.couleur), a.brillance))
            })(),
            "aspect-supprimer" => (|| {
                let id = self.aspect_choisi.clone().ok_or("aucun aspect choisi (aspect-choisir)")?;
                self.supprimer_aspect(&id)
            })(),
            "aspects" => Ok(self.catalogue.as_ref().map_or("catalogue non lu".into(), |c| c.aspects.iter().map(|a| format!("{} « {} » brillance {}", a.id, a.nom, a.brillance)).collect::<Vec<_>>().join("\n"))),
            "aspect" => (|| {
                let aide = "aspect <brique|etape> <id|nom|aucun> (copie de travail de la cellule active ; etape : l'étape choisie)";
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let quoi = m.get(2..).map(|x| x.join(" ")).unwrap_or_default();
                let aspect = match quoi.as_str() {
                    "" => return Err(aide.into()),
                    "aucun" => String::new(),
                    q => self.catalogue.as_ref().and_then(|c| c.aspects.iter().find(|a| a.id == q || a.nom.eq_ignore_ascii_case(q))).map(|a| a.id.clone()).ok_or(format!("aspect inconnu : {q}"))?,
                };
                let etape = match m.get(1).map(|x| x.as_str()) {
                    Some("brique") => None,
                    Some("etape") => Some(self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.choisie.clone()).ok_or("aucune étape choisie")?),
                    _ => return Err(aide.into()),
                };
                self.changer_aspect(vi, etape.as_deref(), &aspect)?;
                Ok(format!("aspect {} : {}", etape.as_deref().unwrap_or("de la brique"), if aspect.is_empty() { "aucun" } else { &aspect }))
            })(),
            "exporter" => (|| {
                let aide = "exporter <brique> <niveau>";
                let n: usize = m.last().and_then(|x| x.parse().ok()).filter(|n| *n < csg::NIVEAUX).ok_or(aide)?;
                let quoi = m[1..m.len() - 1].join(" ");
                let c = self.catalogue.as_ref().ok_or("catalogue non lu")?;
                let id = c.briques().iter().find(|b| b.nom.eq_ignore_ascii_case(&quoi) || b.id == quoi).map(|b| b.id.clone()).ok_or(format!("brique introuvable : {quoi}"))?;
                self.exporter_lod(&id, n)
            })(),
            "importer" => (|| {
                let aide = "importer [<fichier.obj> [échelle] [telle|centre|base] | ajouter | nouvelle]";
                match m.get(1).map(|x| x.as_str()) {
                    None => {
                        self.relire();
                        Ok(format!("{} fichier(s) dans import : {}", self.import_fichiers.len(), self.import_fichiers.join(", ")))
                    }
                    Some("ajouter") => self.importer_maillage(false),
                    Some("nouvelle") => self.importer_maillage(true),
                    Some(f) => {
                        let e = match m.get(2) {
                            Some(x) => x.replace(',', ".").parse::<f64>().ok().filter(|x| *x > 0.0).ok_or(aide)?,
                            None => 1.0,
                        };
                        let o = match m.get(3) {
                            Some(x) => crate::import::Origine::lire(x).ok_or(aide)?,
                            None => crate::import::Origine::TelleQuelle,
                        };
                        self.analyser_import(f, e, o)
                    }
                }
            })(),
            "axes" => (|| {
                match m.get(1).map(|x| x.as_str()) {
                    Some("oui") | Some("non") => {
                        let c = self.cellules.get_mut(&self.active).ok_or("pas de cellule active")?;
                        c.axes = m[1] == "oui";
                    }
                    Some(_) => {
                        let n: Vec<f64> = m[1..].iter().filter_map(|x| x.replace(',', ".").parse().ok()).collect();
                        let [l, p, t] = n[..] else { return Err("axes [oui|non] ou axes <longueur> <pas> <taille>".to_string()) };
                        gizmo_valide([l, p, t])?;
                        self.gizmo = [l, p, t];
                    }
                    None => {}
                }
                let montres = self.cellules.get(&self.active).is_some_and(|c| c.axes);
                let [l, p, t] = self.gizmo;
                Ok(format!("cellule {} : axes {}, longueur {}, pas {}, taille {}", self.active, if montres { "montrés" } else { "cachés" }, fr(l), fr(p), fr(t)))
            })(),
            "corbeille" => (|| {
                let id = m.get(2).ok_or("corbeille <brique|construction> <id>")?.clone();
                match m.get(1).map(|x| x.as_str()) {
                    Some("brique") => self.jeter_brique(&id),
                    Some("construction") => self.jeter_construction(&id),
                    _ => Err("corbeille <brique|construction> <id>".into()),
                }
            })(),
            "brique-nom" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                m.get(1).ok_or("brique-nom <nom>")?;
                self.modifier(vi, "", &Champ::NomBrique, &m[1..].join(" "))?;
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                Ok(format!("{} « {} », aspect {}, révision {}", e.brique.id, e.brique.nom, if e.brique.aspect.is_empty() { "aucun" } else { &e.brique.aspect }, e.revision))
            })(),
            "brique-tags" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                self.modifier(vi, "", &Champ::TagsBrique, &m[1..].join(" "))?;
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                let t = if e.brique.tags.is_empty() { "aucun".to_string() } else { e.brique.tags.join(" · ") };
                Ok(format!("{} « {} », tags {t}, révision {}", e.brique.id, e.brique.nom, e.revision))
            })(),
            "brique-famille" => (|| {
                // 7.40 : « aucune » retire la famille
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let t = m[1..].join(" ");
                if !t.is_empty() {
                    self.choisir_famille(vi, if t.trim() == "aucune" { "" } else { &t })?;
                }
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                let fp = self.familles_proposees(&e.brique.famille);
                Ok(format!("{} « {} », famille {}, révision {}\nproposées : {}", e.brique.id, e.brique.nom, if e.brique.famille.is_empty() { "aucune" } else { e.brique.famille.as_str() }, e.revision, if fp.is_empty() { "aucune".into() } else { fp.join(" · ") }))
            })(),
            "catalogue-arbre" => (|| {
                // 7.40 : sans argument, l'arbre tel que le panneau le montre ;
                // tout : toutes les branches dépliées ou repliées
                let aide = "catalogue-arbre [<chemin>|tout [oui|non]]";
                let c = self.catalogue.as_ref().ok_or("catalogue non lu")?;
                if m.len() > 1 {
                    let fin = m.last().map(|x| x.as_str());
                    let drapeau = match fin {
                        Some("oui") => Some(true),
                        Some("non") => Some(false),
                        _ => None,
                    };
                    let n = m.len() - usize::from(drapeau.is_some());
                    let p = crate::modele::lire_famille(&m[1..n].join(" "));
                    if p.is_empty() {
                        return Err(aide.into());
                    }
                    if p == "tout" {
                        self.branches_ouvertes.clear();
                        if drapeau != Some(false) {
                            for br in c.briques() {
                                let mut q = String::new();
                                let ch = if br.famille.is_empty() { NON_CLASSEES } else { br.famille.as_str() };
                                for s in ch.split('/') {
                                    if !q.is_empty() {
                                        q.push('/');
                                    }
                                    q += s;
                                    self.branches_ouvertes.insert(q.clone());
                                }
                            }
                        }
                    } else {
                        let ouvrir = drapeau.unwrap_or(!self.branches_ouvertes.contains(&p));
                        if ouvrir {
                            self.branches_ouvertes.insert(p);
                        } else {
                            self.branches_ouvertes.remove(&p);
                        }
                    }
                }
                let c = self.catalogue.as_ref().ok_or("catalogue non lu")?;
                let choisie = self.brique_choisie().cloned();
                let vues: Vec<usize> = (0..c.briques().len()).filter(|&i| choisie.as_ref() == Some(&c.briques()[i].id) || garde_tags(&self.filtre_tags, &c.briques()[i])).collect();
                let filtre = !self.filtre_tags.is_empty();
                let l = c.briques();
                let lignes: Vec<String> = arbre_catalogue(l, &vues, &|p: &str| filtre || self.branches_ouvertes.contains(p))
                    .iter()
                    .map(|r| match r {
                        RangCatalogue::Branche(p, prof, n, o) => format!("{}{} {p} · {n}", "  ".repeat(*prof), if *o { "⌄" } else { "›" }),
                        RangCatalogue::Seule(i, prof) => format!("{}{} [{}]", "  ".repeat(*prof), l[*i].nom, l[*i].id),
                        RangCatalogue::Serie(t, m, prof) => format!("{}{t} : {}", "  ".repeat(*prof), m.iter().map(|(i, d)| format!("{d} [{}]", l[*i].id)).collect::<Vec<_>>().join(" · ")),
                    })
                    .collect();
                Ok(lignes.join("\n"))
            })(),
            "brique-tag-ajouter" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                m.get(1).ok_or("brique-tag-ajouter <tag>")?;
                self.ajouter_tag(vi, &m[1..].join(" "))?;
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                Ok(format!("{} « {} », tags {}, révision {}", e.brique.id, e.brique.nom, e.brique.tags.join(" · "), e.revision))
            })(),
            "filtre-tags" => (|| {
                // Sans argument : l'état ; « aucun » : plus de filtre ; sinon les tags
                if m.len() > 1 {
                    let t = m[1..].join(" ");
                    self.filtre_tags = if t.trim() == "aucun" { Vec::new() } else { crate::modele::lire_tags(&t) };
                }
                let c = self.catalogue.as_ref().ok_or("catalogue non lu")?;
                let vues: Vec<&str> = c.briques().iter().filter(|br| garde_tags(&self.filtre_tags, br)).map(|br| br.nom.as_str()).collect();
                let tous: Vec<String> = compte_tags(c.briques(), &self.filtre_tags).iter().map(|(t, n)| format!("{t} {n}")).collect();
                Ok(format!(
                    "filtre : {} ; {} briques sur {} : {}\ntags : {}",
                    if self.filtre_tags.is_empty() { "aucun".to_string() } else { self.filtre_tags.join(" · ") },
                    vues.len(),
                    c.briques().len(),
                    vues.join(" · "),
                    tous.join(" · ")
                ))
            })(),
            "tags-deplier" => (|| {
                let quoi = m.get(1).map(|x| x.as_str()).ok_or("tags-deplier <proposes|filtre> [oui|non]")?;
                let drapeau = match quoi {
                    "proposes" => &mut self.proposes_ouverts,
                    "filtre" => &mut self.filtre_ouvert,
                    _ => return Err("tags-deplier <proposes|filtre> [oui|non]".into()),
                };
                match m.get(2).map(|x| x.as_str()) {
                    Some("oui") => *drapeau = true,
                    Some("non") => *drapeau = false,
                    None => {}
                    _ => return Err("tags-deplier <proposes|filtre> [oui|non]".into()),
                }
                Ok(format!("{quoi} : {}", if *drapeau { "dépliés" } else { "repliés" }))
            })(),
            "tags-proposes" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let deja = self.verses[vi].edition.as_ref().map(|e| e.brique.tags.clone()).unwrap_or_default();
                let p = self.tags_proposes(&deja);
                Ok(if p.is_empty() { "aucun tag à proposer".into() } else { p.join(" · ") })
            })(),
            "palette" => (|| {
                let id = self.aspect_choisi.clone();
                let g = match m.get(1).map(|x| x.as_str()) {
                    None => {
                        let l = self.catalogue.as_ref().map(|c| c.palette.iter().map(|c| stock::couleur(*c)).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                        let e = self.edition_couleur.as_ref().map_or("éditeur fermé".to_string(), |e| format!("éditeur {} : tsl {:.0} {:.0} {:.0}, {}", e.rang.map_or("ajout".to_string(), |k| format!("pastille {k}")), e.tsl[0], e.tsl[1] * 100.0, e.tsl[2] * 100.0, stock::couleur(crate::modele::de_tsl(e.tsl))));
                        return Ok(format!("palette : {l}\n{e}"));
                    }
                    Some("plus") => GesteCouleur::Plus,
                    Some("valider") => GesteCouleur::Valider,
                    Some("supprimer") => GesteCouleur::Supprimer,
                    Some("tsl") => {
                        let v: Vec<f32> = m[2..].iter().filter_map(|x| x.replace(',', ".").parse().ok()).collect();
                        let [h, s, l] = v[..] else { return Err("palette tsl <teinte 0-360> <saturation %> <luminosité %>".into()) };
                        let e = self.edition_couleur.as_mut().ok_or("éditeur fermé (palette plus, ou palette <n>)")?;
                        e.tsl = [h.rem_euclid(360.0), (s / 100.0).clamp(0.0, 1.0), (l / 100.0).clamp(0.0, 1.0)];
                        return Ok(format!("aperçu {}", stock::couleur(crate::modele::de_tsl(e.tsl))));
                    }
                    Some(x) => GesteCouleur::Pastille(x.parse().map_err(|_| "palette [n | plus | tsl t s l | valider | supprimer]")?),
                };
                let id = id.ok_or("aucun aspect choisi (aspect-choisir)")?;
                self.geste_couleur(&id, g)?;
                Ok(match &self.edition_couleur {
                    Some(e) => format!("éditeur ouvert ({}), tsl {:.0} {:.0} {:.0}", e.rang.map_or("ajout".to_string(), |k| format!("pastille {k}")), e.tsl[0], e.tsl[1] * 100.0, e.tsl[2] * 100.0),
                    None => "éditeur fermé".into(),
                })
            })(),
            "enregistrer" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                self.enregistrer(vi, m.get(1).is_some_and(|x| x == "copie"))
            })(),
            "abandonner" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let v = self.verses.get_mut(vi).ok_or("pas de verse")?;
                v.edition.take().ok_or("pas de copie de travail")?;
                self.saisie = None;
                Ok("modifications abandonnées".into())
            })(),
            "slots" => (|| {
                let e = self.verse_de(self.active).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
                let mut r = format!("{} {} : {} slots ({} répétitions comprises)\n", e.brique.id, e.brique.nom, e.brique.slots.len(), e.brique.slots.iter().map(|s| s.compte()).sum::<usize>());
                for (n, s) in e.brique.slots.iter().enumerate() {
                    let choisi = if e.slot.as_ref() == Some(&s.id) { " *" } else { "" };
                    let reps: Vec<String> = s.repetitions.iter().map(|x| format!("{} × ({} {} {})", x.nombre, x.pas[0], x.pas[1], x.pas[2])).collect();
                    let reps = if reps.is_empty() { String::new() } else { format!(", répétitions {}", reps.join(", ")) };
                    let nom = self.catalogue.as_ref().map_or(s.type_id.as_str(), |c| c.nom_type(&s.type_id));
                    r += &format!("{} {} {}{choisi} : position {} {} {}, quaternion {} {} {} {}, orientation {}{reps}\n", n + 1, s.id, nom, s.position[0], s.position[1], s.position[2], s.quaternion[0], s.quaternion[1], s.quaternion[2], s.quaternion[3], slots::orientation(s.quaternion));
                }
                Ok(r.trim_end().to_string())
            })(),
            "slot" | "slot-type" | "slot-position" | "slot-tourner" | "slot-droit" | "slot-repetition" | "slot-poser" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
                let id = e.slot.clone();
                let arg = |i: usize| m.get(i).map(|s| s.as_str()).unwrap_or("");
                let g = match m[0].as_str() {
                    "slot" => match arg(1) {
                        "aucun" => GesteSlot::Choisir(None),
                        "ajouter" => GesteSlot::Ajouter,
                        "dupliquer" => GesteSlot::Dupliquer,
                        "supprimer" => GesteSlot::Supprimer,
                        x => {
                            let n: usize = x.parse().map_err(|_| "slot <n|aucun|ajouter|dupliquer|supprimer>".to_string())?;
                            GesteSlot::Choisir(Some(e.brique.slots.get(n.wrapping_sub(1)).ok_or(format!("pas de slot {n}"))?.id.clone()))
                        }
                    },
                    "slot-type" => {
                        let types: Vec<String> = self.catalogue.as_ref().and_then(|c| c.meca()).map(|m| m.types.iter().map(|t| t.id.clone()).collect()).unwrap_or_default();
                        let t = match arg(1).parse::<usize>() {
                            Ok(n) => types.get(n.wrapping_sub(1)).cloned().ok_or(format!("pas de type {n}"))?,
                            Err(_) => arg(1).to_string(),
                        };
                        GesteSlot::Type(t)
                    }
                    "slot-position" => {
                        let s = id.clone().ok_or("aucun slot choisi")?;
                        for k in 0..3 {
                            self.modifier(vi, &s, &Champ::Position(k), m.get(1 + k).ok_or("trois valeurs : x y z")?)?;
                        }
                        return Ok(format!("{s} : position modifiée"));
                    }
                    "slot-tourner" => {
                        let axe = ["x", "y", "z"].iter().position(|x| *x == arg(1)).ok_or("slot-tourner <x|y|z> <degrés>")?;
                        let deg = lire_nombre(arg(2))?;
                        let garde = self.angle_slot;
                        self.angle_slot = 90.0;
                        let r = self.geste_slot(vi, GesteSlot::Tourner(axe, deg));
                        self.angle_slot = garde;
                        r?;
                        let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                        let s = e.slot.as_ref().and_then(|id| e.brique.slots.iter().find(|x| &x.id == id)).ok_or("aucun slot choisi")?;
                        return Ok(format!("{} : orientation {}", s.id, slots::orientation(s.quaternion)));
                    }
                    "slot-droit" => GesteSlot::Droit,
                    "slot-poser" => {
                        let usage = "slot-poser <rN> [inverse]";
                        let nom = m.get(1).ok_or(usage)?;
                        let k = self.metro.reperes.iter().position(|r| &r.nom == nom).ok_or(format!("repère {nom} inconnu"))?;
                        let inverse = match m.get(2).map(String::as_str) {
                            None => false,
                            Some("inverse") => true,
                            _ => return Err(usage.into()),
                        };
                        self.geste_slot(vi, GesteSlot::PoserRepere(k, inverse))?;
                        let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                        let s = e.slot.as_ref().and_then(|id| e.brique.slots.iter().find(|x| &x.id == id)).ok_or("aucun slot choisi")?;
                        return Ok(format!("{} : position {} · orientation {}", s.id, s.position.iter().map(|x| fin(*x)).collect::<Vec<_>>().join(" "), slots::orientation(s.quaternion)));
                    }
                    _ => match arg(1) {
                        "ajouter" => GesteSlot::AjouterRepetition,
                        "retirer" => GesteSlot::RetirerRepetition(arg(2).parse::<usize>().map_err(|_| "slot-repetition retirer <i>".to_string())?.wrapping_sub(1)),
                        x => {
                            let i: usize = x.parse::<usize>().map_err(|_| "slot-repetition <ajouter | retirer i | i n dx dy dz>".to_string())?.wrapping_sub(1);
                            let s = id.clone().ok_or("aucun slot choisi")?;
                            for j in 0..4 {
                                self.modifier(vi, &s, &Champ::Repetition(i, j), m.get(2 + j).ok_or("slot-repetition i n dx dy dz")?)?;
                            }
                            return Ok(format!("{s} : répétition {} modifiée", i + 1));
                        }
                    },
                };
                self.geste_slot(vi, g)?;
                let e = self.verses[vi].edition.as_ref().ok_or("plus de copie de travail")?;
                Ok(format!("slot choisi : {} ({} slots, {} modifications)", e.slot.as_deref().unwrap_or("aucun"), e.brique.slots.len(), e.revision))
            })(),
            "etape" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
                let a = e.brique.csg.as_ref().ok_or("pas d'arbre")?;
                let quoi = m.get(1).ok_or("etape <n|aucune>")?;
                if quoi == "aucune" {
                    e.choisie = None;
                    return Ok("aucune étape choisie".into());
                }
                let n: usize = quoi.parse().map_err(|_| format!("etape <n|aucune> : {quoi}"))?;
                let i = rangees(a).get(n.wrapping_sub(1)).map(|x| x.i).ok_or(format!("pas d'étape {n}"))?;
                let et = &a.etapes[i];
                let r = format!("étape {} {} ({}) choisie", et.id, et.nom, genre_fr(&et.genre));
                e.choisie = Some(et.id.clone());
                Ok(r)
            })(),
            "cellule" => (|| {
                let f = nombre(1)? as CelluleId;
                if !self.cellules.contains_key(&f) {
                    return Err(format!("pas de cellule {f}"));
                }
                self.active = f;
                Ok(format!("cellule {f} active"))
            })(),
            "partager" => (|| {
                let sens = match m.get(1).map(|s| s.as_str()) {
                    Some("colonnes") => Sens::Colonnes,
                    Some("lignes") => Sens::Lignes,
                    _ => return Err("partager <colonnes|lignes>".into()),
                };
                let n = self.surface.partager(self.active, sens).ok_or("cellule active introuvable")?;
                self.suivre_surface();
                Ok(format!("cellule {n} née de la cellule {}", self.active))
            })(),
            "fermer" => {
                let f = self.active;
                if !self.surface.fermer(f) {
                    return Some(Err("la dernière cellule ne se ferme pas".into()));
                }
                self.suivre_surface();
                Ok(format!("cellule {f} fermée, cellule {} active", self.active))
            }
            "eclairage" => {
                let Some(c) = self.cellules.get_mut(&self.active) else { return Some(Err("pas de cellule active".into())) };
                if let Some(x) = m.get(1) {
                    let Some(e) = Eclairage::de(x) else { return Some(Err(format!("éclairage {x} inconnu : doux, standard ou brillant"))) };
                    c.eclairage = e;
                }
                Ok(format!("cellule {} : éclairage {}", self.active, c.eclairage.nom()))
            }
            "menu" => {
                match m.get(1).map(|s| s.as_str()) {
                    Some("verse") => self.surface.ouvrir_menu(self.active, true),
                    Some("mode") => self.surface.ouvrir_menu(self.active, false),
                    _ => self.surface.fermer_menu(),
                }
                Ok("menu".into())
            }
            "verse" => (|| {
                match m.get(1).map(|s| s.as_str()) {
                    None => {}
                    Some("nouveau") => self.montrer_verse(self.active, Choix::Nouveau),
                    Some("supprimer") => {
                        let i = m.get(2).and_then(|n| n.parse::<usize>().ok()).filter(|i| (1..=self.verses.len()).contains(i)).ok_or(format!("verse supprimer 1 à {}", self.verses.len()))?;
                        if self.cellules.values().any(|c| c.verse == i - 1) {
                            return Err(format!("{} est montré par une cellule", self.verses[i - 1].nom));
                        }
                        let nom = self.verses[i - 1].nom.clone();
                        self.montrer_verse(self.active, Choix::Supprimer(i - 1));
                        return Ok(format!("{nom} supprimé"));
                    }
                    Some(n) => {
                        let i = n.parse::<usize>().ok().filter(|i| (1..=self.verses.len()).contains(i)).ok_or(format!("verse 1 à {}", self.verses.len()))?;
                        self.montrer_verse(self.active, Choix::Element(i - 1));
                    }
                }
                let v = self.verse_de(self.active).ok_or("pas de cellule active")?;
                Ok(format!("cellule {} : {}, {}", self.active, v.nom, v.contenu().unwrap_or("aucune brique".into())))
            })(),
            "diagnostic" => {
                let Some(r) = self.rendu_choisi().filter(|r| !r.diagnostics_en_cours) else { return Some(Err("calcul en cours".into())) };
                let mut s = match &r.diagnostic {
                    Some(d) => format!("brique : {}", d.resume()),
                    None => "rien à diagnostiquer".into(),
                };
                for (nom, genre, d) in &r.etapes_en_defaut {
                    s += &format!("\nétape {nom} ({genre}, {} triangles) : {}", d.triangles, d.resume());
                }
                Ok(s)
            }
            "rendu" => {
                let mut r = self.etat_rendu();
                for x in self.rendu_choisi().map(|r| r.remarques.as_slice()).unwrap_or(&[]) {
                    r += &format!("\n{x}");
                }
                Ok(r)
            }
            "construction-nom" => (|| {
                let t = m[1..].join(" ");
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let v = self.verses.get(vi).ok_or("pas de verse")?;
                if v.est_vide() || v.a_charger.is_some() {
                    return Err("le verse de la cellule active ne montre pas de construction".into());
                }
                let (brouillon, id) = (v.brouillon || v.libre(), v.assemblage.id.clone());
                let msg = if brouillon { self.renommer_assemblage(vi, &t)? } else { self.renommer_construction(&id, &t)? };
                if brouillon {
                    self.avis_assemblage = Some(msg.clone());
                } else {
                    self.avis_catalogue = Some(msg.clone());
                }
                Ok(msg)
            })(),
            "ouvrir" => (|| {
                let n = self.catalogue.as_ref().map_or(0, |c| c.constructions.len());
                let i = match m.get(1) {
                    None => 0,
                    Some(x) => x.parse::<usize>().ok().filter(|i| (1..=n).contains(i)).map(|i| i - 1).ok_or(format!("ouvrir 1 à {n}"))?,
                };
                let nom = self.ouvrir(i)?;
                Ok(format!("verse {nom} : {}, montré par la cellule {}", briques(self.verse_de(self.active).map_or(0, |v| v.instances().len()), true), self.active))
            })(),
            "exemples" => self.installer_exemples(),
            "catalogue" => {
                if m.get(1).map(|s| s.as_str()) == Some("relire") || self.catalogue.is_none() {
                    self.rendus.clear();
                    self.relire();
                }
                match &self.catalogue {
                    Some(c) => Ok(c.resume()),
                    None => Err("pas de racine du stockage".into()),
                }
            }
            "meca" | "meca-choisir" | "meca-nouveau" | "meca-nom" | "meca-supprimer" | "meca-dupliquer" | "meca-replier" | "meca-souder" | "meca-paire" | "meca-ddl" | "meca-enregistrer" | "meca-abandonner" => self.piloter_meca(m),
            "slots-ecran" | "construction-maj" | "enregistrer-assemblage" | "assembleur-choisir" | "assembleur-jonction" | "assembleur-regler" | "assembleur-retirer" | "assembleur-retourner" | "verrou" => self.piloter_assembleur(m),
            "recette" => self.piloter_recette(m),
            "graphe" => (|| {
                let f = match m.get(1) {
                    Some(x) => x.parse().map_err(|_| format!("« {x} » : un numéro de cellule"))?,
                    None => self.active,
                };
                self.decrire_graphe(f)
            })(),
            "graphe-liaison" | "graphe-regler" | "graphe-entrainer" => self.piloter_classe(m),
            "graphe-fermer" => self.piloter_fermeture(m),
            "graphe-recentrer" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                self.recentrer_bati(vi)
            })(),
            "graphe-exporter" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let n = match m.get(1) {
                    Some(x) => x.parse::<usize>().ok().filter(|n| *n <= 3).ok_or("graphe-exporter [niveau 0 à 3]")?,
                    None => self.glb_niveau,
                };
                let r = self.exporter_glb(vi, n);
                self.avis_glb = Some((vi, r.clone().unwrap_or_else(|e| e)));
                r
            })(),
            "panneau-defiler" => (|| {
                const USAGE: &str = "panneau-defiler <briques|meca|constructions|profils|aspects> <px|haut|bas>";
                let nom = m.get(1).ok_or(USAGE)?;
                let &(p, ..) = PANNEAUX.iter().find(|e| simple(e.3) == simple(nom) || simple(e.3).split(|c: char| !c.is_alphanumeric()).next() == Some(simple(nom).as_str())).ok_or(format!("panneau inconnu : {nom}"))?;
                let corps = match p {
                    Panneau::Briques | Panneau::Meca | Panneau::Constructions => sub_id(id("corps-catalogue"), p as usize),
                    Panneau::Aspects => PANNEAU_ASPECTS,
                    Panneau::Profils => profils::PANNEAU_PROFILS,
                    _ => return Err("ce panneau ne défile pas par le pilote".into()),
                };
                let x = self.scrolls.entry(corps).or_insert((0.0, 0.0));
                x.0 = match m.get(2).map(|s| s.as_str()) {
                    Some("haut") => 0.0,
                    Some("bas") => x.1,
                    Some(v) => lire_nombre(v).map_err(|_| USAGE.to_string())? as f32,
                    None => return Err(USAGE.into()),
                }
                .max(0.0);
                Ok(format!("défilement {:.0} px (contenu {:.0} px ; ramené à la hauteur du panneau au prochain dessin)", x.0, x.1))
            })(),
            "graphe-bati" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let n = self.verses.get(vi).and_then(|v| v.graphe.as_ref()).map(|g| g.classes.len()).ok_or("pas de graphe pour le verse de la cellule active")?;
                match m.get(1).map(|s| s.as_str()) {
                    Some("auto") => self.choisir_bati(vi, None),
                    Some(x) => {
                        let i: usize = x.parse().ok().filter(|i| (1..=n).contains(i)).ok_or(format!("graphe-bati 1 à {n} ou auto"))?;
                        self.choisir_bati(vi, Some(i - 1))
                    }
                    None => Err("graphe-bati <n|auto>".into()),
                }
            })(),
            "graphe-classe" => (|| {
                let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
                let n = self.verses.get(vi).and_then(|v| v.graphe.as_ref()).map(|g| g.classes.len()).ok_or("pas de graphe pour le verse de la cellule active")?;
                match m.get(1).map(|s| s.as_str()) {
                    Some("aucune") => {
                        self.classe_choisie.remove(&vi);
                    }
                    Some(x) => {
                        let i: usize = x.parse().ok().filter(|i| (1..=n).contains(i)).ok_or(format!("graphe-classe 1 à {n} ou aucune"))?;
                        self.classe_choisie.insert(vi, i - 1);
                    }
                    None => return Err("graphe-classe <n|aucune>".into()),
                }
                self.decrire_graphe(self.active)
            })(),
            "brique" => (|| {
                let quoi = m[1..].join(" ");
                if quoi == "aucune" {
                    self.choisir(None);
                    return Ok("aucune brique".into());
                }
                let c = self.catalogue.as_ref().ok_or("catalogue non lu")?;
                let br = match quoi.parse::<usize>() {
                    Ok(n) => c.briques().get(n),
                    Err(_) => c.briques().iter().find(|b| b.nom.eq_ignore_ascii_case(&quoi) || b.id == quoi),
                }
                .ok_or(format!("brique introuvable : {quoi}"))?;
                let r = format!("brique {} ({}), {} slots", br.nom, br.id, br.slots.iter().map(|s| s.compte()).sum::<usize>());
                let id = br.id.clone();
                self.choisir(Some(id));
                Ok(r)
            })(),
            _ => return None,
        })
    }

    fn scene(&self, w: Rect) -> Scene {
        let mut vues = Vec::new();
        for p in self.surface.placees() {
            let (r, Some(cel)) = (p.contenu, self.cellules.get(&p.id)) else { continue };
            if r.w < 1.0 || r.h < 1.0 {
                continue;
            }
            let Some(v) = self.verses.get(cel.verse) else { continue };
            // Une cellule Profil : la construction en calque sous la toile (6.80)
            if self.mode(p.id) == MODE_PROFIL {
                if let Some((t, mvp, eye)) = self.vue_fond_profil(p.id) {
                    vues.push(Vue3d { rect: t, mvp, objets: self.objets_fond(p.id), cube: false, eclairage: cel.eclairage, oeil: eye });
                }
                continue;
            }
            if !self.en_3d(p.id) {
                continue;
            }
            // Une cellule Réseau : la vue en haut, que le réseau dessine, sur la
            // construction du verse en calque s'il est montré (6.40)
            if self.mode(p.id) == MODE_RESEAU {
                let r = reseaux::zones_reseau(r).0;
                let (mvp, eye) = reseaux::vue_reseau(&cel.cam, cel.vue_axe, r);
                vues.push(Vue3d { rect: r, mvp, objets: self.objets_fond(p.id), cube: false, eclairage: cel.eclairage, oeil: eye });
                continue;
            }
            // Une cellule Maillage : la vue en haut, le maillage choisi
            if self.mode(p.id) == MODE_MAILLAGE {
                let r = reseaux::zones_reseau(r).0;
                let (_, mvp, eye) = vue(&cel.cam, r);
                let objets = self.objets_maillage();
                vues.push(Vue3d { rect: r, mvp, cube: objets.is_empty(), objets, eclairage: cel.eclairage, oeil: eye });
                continue;
            }
            let (_, mvp, eye) = vue(&cel.cam, r);
            let objets = if self.mode(p.id) == MODE_ASSEMBLEUR {
                self.objets_assembleur(p.id)
            } else if self.mode(p.id) == MODE_APERCU {
                self.objets_apercu()
            } else {
                // Un assemblage verrouillé peut se déposer dans une cellule de tout mode
                let mut o = self.objets(v, self.mode(p.id));
                o.extend(self.fantome(p.id));
                o
            };
            let cube = if self.mode(p.id) == MODE_APERCU { objets.is_empty() } else { v.contenu().is_none() };
            vues.push(Vue3d { rect: r, mvp, objets, cube, eclairage: cel.eclairage, oeil: eye });
        }
        let [r, g, b, _] = COULEUR_CUBE;
        Scene {
            workspace: w,
            vues,
            fond: Theme::default().couleurs().fond,
            color: [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0],
            tint: 0.25,
        }
    }
}

/// Le petit personnage du pilotage (celui de Flow), en pixels, centré dans `z` :
/// orange quand le pilotage est armé, pâle sinon.
fn dessiner_pilote(cx: &mut Cx, z: Rect, arme: bool) {
    // 9 × 6 cases : la tête et le corps, les yeux (o), les bras, les pattes
    const MOTIF: [&str; 6] = [".#######.", ".#o###o#.", "#########", ".#######.", ".#.#.#.#.", ".#.#.#.#."];
    let col = cx.couleurs();
    let corps = if arme { [217, 119, 87, 255] } else { col.pale };
    let case = (z.h * 0.5 / MOTIF.len() as f32).max(1.0).round();
    let (w, h) = (9.0 * case, MOTIF.len() as f32 * case);
    let (x0, y0) = ((z.cx() - w / 2.0).round(), (z.cy() - h / 2.0).round());
    for (j, ligne) in MOTIF.iter().enumerate() {
        for (i, c) in ligne.chars().enumerate() {
            let couleur = match c {
                '#' => corps,
                'o' => col.surface,
                _ => continue,
            };
            cx.dl.rrect(Rect::new(x0 + i as f32 * case, y0 + j as f32 * case, case, case), 0.0, couleur);
        }
    }
}

/// Un nombre saisi (la virgule vaut le point).
fn lire_nombre(texte: &str) -> Result<f64, String> {
    let x: f64 = texte.trim().replace(',', ".").parse().map_err(|_| format!("« {} » n'est pas un nombre", texte.trim()))?;
    if x.is_finite() { Ok(x) } else { Err("nombre invalide".into()) }
}

/// Une ligne dépliable de diagnostic : le niveau de détail (sa clé de dépli, la
/// brique et le niveau), son résumé, son détail, s'il signale une anomalie.
pub(super) struct LigneDiagnostic {
    cle: (String, usize),
    texte: String,
    details: Vec<String>,
    alerte: bool,
}

/// Les diagnostics dépliables d'une brique (`App::lignes_diagnostics`) ; la clé de
/// celui touché, à déplier ou replier.
fn dessiner_diagnostics(cx: &mut Cx, b: &mut Body, base: Id, lignes: &[LigneDiagnostic], deplies: &HashSet<(String, usize)>) -> Option<(String, usize)> {
    let mut touche = None;
    for (n, l) in lignes.iter().enumerate() {
        let details: Vec<String> = l.details.clone();
        if cx.note_depliable(b, sub_id(base, n), deplies.contains(&l.cle), "Diagnostic", &format!(" · niveau {} : {}", l.cle.1, l.texte), l.alerte, &details) {
            touche = Some(l.cle.clone());
        }
    }
    touche
}

/// Les liens Enregistrer une copie, Enregistrer, Abandonner d'une copie de travail
/// (le lien touché).
fn liens_copie(cx: &mut Cx, b: &mut Body, id: Id, e: &Copie, abandon: Option<u64>, modifiee: bool) -> Option<&'static str> {
    let mut liens = vec!["Enregistrer une copie"];
    if modifiee {
        liens.push("Enregistrer");
        liens.push(if abandon == Some(e.uid) { "Confirmer l'abandon" } else { "Abandonner" });
    }
    cx.liens(b, id, &liens).map(|i| liens[i])
}

/// Une rangée de champs sous un libellé (au-dessus s'ils ne tiennent pas à côté),
/// numériques sauf un nom. Le champ qui prend le focus devient `nouvelle`.
#[allow(clippy::too_many_arguments)]
fn rangee_champs(cx: &mut Cx, b: &mut Body, saisie: &mut Option<Saisie>, clavier: &mut Clavier, nouvelle: &mut Option<Saisie>, cle: impl Fn(usize) -> Id, libelle: &str, champs: Vec<(Champ, String)>, vi: usize, objet: &str) {
    let (dp, pale) = (cx.dp, cx.couleurs().pale);
    let x0 = b.x + 8.0 * dp;
    let h = (cx.commande() * 0.8).round();
    let ecart = 6.0 * dp;
    let k = champs.len() as f32;
    let larg = |xl: f32| (b.x + b.w - xl - ecart * (k - 1.0)) / k;
    // Sans libellé (4.80.1), les champs prennent toute la largeur
    let dessus = !libelle.is_empty() && k > 1.0 && larg(x0 + 70.0 * dp) < 56.0 * dp;
    let xl = if libelle.is_empty() { b.x } else if dessus { x0 } else { x0 + 70.0 * dp };
    if dessus {
        cx.text_at(x0, b.y + 10.0 * dp, libelle, 13.5, pale);
        b.y += 20.0 * dp;
    }
    let y = b.y + 3.0 * dp;
    if !dessus && !libelle.is_empty() {
        cx.text_at(x0, y + h / 2.0, libelle, 13.5, pale);
    }
    let texte = champs.iter().any(|c| matches!(c.0, Champ::NomMeca | Champ::NomConstruction | Champ::NomAssemblage | Champ::Aspect(0 | 1) | Champ::NomProfil | Champ::NomReseau | Champ::NomSommet | Champ::NomMaille));
    let w = if texte { larg(xl) } else if k == 1.0 { larg(xl).min(120.0 * dp) } else { larg(xl).max(30.0 * dp) };
    champs_a(cx, b, saisie, clavier, nouvelle, &cle, champs, vi, objet, Rect::new(xl, y, w, h), ecart, texte);
    b.y += h + ecart;
}

/// Des champs côte à côte, chacun de la taille de `r`, le premier en `r`, les
/// suivants à `ecart` les uns des autres (6.60.1 : tirés de `rangee_champs`,
/// pour les rangées composées à la main).
fn champs_a(cx: &mut Cx, b: &Body, saisie: &mut Option<Saisie>, clavier: &mut Clavier, nouvelle: &mut Option<Saisie>, cle: &impl Fn(usize) -> Id, champs: Vec<(Champ, String)>, vi: usize, objet: &str, r: Rect, ecart: f32, texte: bool) {
    for (j, (ch, valeur)) in champs.into_iter().enumerate() {
        let c = cle(j);
        let r = Rect::new(r.x + j as f32 * (r.w + ecart), r.y, r.w, r.h);
        match saisie.as_mut().filter(|s| s.cle == c && s.etape == objet) {
            Some(s) => clavier::champ_dans(cx, b, r, c, "", &mut s.ed, clavier, s.erreur, !texte),
            None => {
                let mut ed = Edition::new(&valeur);
                clavier::champ_dans(cx, b, r, c, "", &mut ed, clavier, false, !texte);
                if clavier.cible == Some(c) && saisie.as_ref().map_or(true, |s| s.cle != c || s.etape != objet) {
                    *nouvelle = Some(Saisie { cle: c, verse: vi, etape: objet.to_string(), champ: ch, ed, erreur: false });
                }
            }
        }
    }
}

/// La projection d'un point de la scène à l'écran (rectangle `c`), avec sa
/// profondeur ; rien derrière l'œil.
fn projection(mvp: Mat4, c: Rect) -> impl Fn([f32; 3]) -> Option<([f32; 2], f32)> {
    move |p: [f32; 3]| {
        let x = mvp[0] * p[0] + mvp[4] * p[1] + mvp[8] * p[2] + mvp[12];
        let y = mvp[1] * p[0] + mvp[5] * p[1] + mvp[9] * p[2] + mvp[13];
        let w = mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15];
        (w > 0.03).then(|| ([c.x + (x / w + 1.0) / 2.0 * c.w, c.y + (1.0 - y / w) / 2.0 * c.h], w))
    }
}

/// Des degrés de liberté en clair : « rotation +z, translation [0, 0.7, 0.7] ».
fn ddls(d: &[Ddl]) -> String {
    let axe = |a: [f32; 3]| -> String {
        for (i, nom) in ["x", "y", "z"].iter().enumerate() {
            let mut u = [0.0; 3];
            for s in [1.0, -1.0] {
                u[i] = s;
                if a == u {
                    return format!("{}{nom}", if s > 0.0 { "+" } else { "-" });
                }
            }
        }
        format!("[{}, {}, {}]", a[0], a[1], a[2])
    };
    let borne = |x: Option<f32>| x.map(|v| format!("{v}")).unwrap_or("…".into());
    d.iter()
        .map(|x| {
            let mut s = format!("{} {}", x.genre, axe(x.axe));
            if x.min.is_some() || x.max.is_some() {
                s += &format!(" de {} à {}", borne(x.min), borne(x.max));
            }
            if let Some(p) = x.pas {
                s += &format!(" par pas de {p}");
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawList;
    use crate::text::Text;
    use crate::ui::Ui;

    #[test]
    fn la_pastille_ouvre_et_referme_son_panneau() {
        let mut app = App::new(1.5);
        assert!(!app.ouvert(Panneau::Interface));
        app.basculer(Panneau::Interface);
        assert!(app.ouvert(Panneau::Interface) && app.shell.end.open);
        app.basculer(Panneau::Interface);
        assert!(!app.ouvert(Panneau::Interface) && !app.shell.end.open);
    }

    #[test]
    fn le_panneau_ouvert_reduit_l_espace() {
        let (mut app, mut ui, mut text, mut dl) = (App::new(1.5), Ui::new(1.5), Text::new(), DrawList::default());
        let screen = Rect::new(0., 0., 1920., 1200.);
        app.basculer(Panneau::Interface);
        let mut s = None;
        for _ in 0..200 {
            dl.clear();
            let mut cx = Cx { ui: &mut ui, text: &mut text, dl: &mut dl, dp: 1.5, theme: Default::default() };
            s = Some(app.frame(&mut cx, screen, 0.016));
            ui.end_frame();
        }
        assert!(s.unwrap().workspace.w < 1700.);
    }
}
