//! Le mode Recette : l'arbre CSG de la brique lu comme des recettes, d'après un
//! croquis de l'utilisateur (2026-12-20). Une autre vue du même arbre que le mode
//! Étapes, qui le modifie aussi (0.45) : toucher une ligne la choisit, elle seule
//! (une transformation, une répétition, une primitive, une chose utilisée, ou le
//! titre d'une chose), et ouvre sous elle ses champs et ses gestes.
//!
//! Une recette est une « chose » nommée : une liste de lignes lues de haut en bas,
//! chacune agissant sur le résultat en cours. Une ligne ajoute (+), retire (−) ou
//! garde l'intersection (&) d'une primitive ou d'une autre chose ; une ligne de
//! transformation (déplacer, tourner, mettre à l'échelle) ou de répétition
//! s'applique à tout ce qui la précède. La couronne marque la chose racine.
//!
//! Les choses que rien n'utilise (hors de la brique) sont montrées d'abord,
//! marquées d'un cube en pointillés ; « Nouvelle chose » en crée une.
//!
//! Lecture de l'arbre : une chose suit la branche `a` d'une opération (la base)
//! jusqu'à sa primitive de départ ; chaque opérande `b` devient une ligne, en
//! ligne si c'est une primitive sans transformation, sinon une chose à part. Une
//! étape que plusieurs renvoient devient aussi une chose, montrée une seule fois.

use super::*;

const RECETTE: Id = id("recette");
const LIGNES_RECETTE: Id = id("lignes-recette");
const ATELIER: Id = id("atelier-recette");
const DIAGRAMME: Id = id("diagramme-recette");
const CHAMPS_RECETTE: Id = id("champs-recette");
const ACTIONS_RECETTE: Id = id("actions-recette");
const NOUVELLE_CHOSE: Id = id("nouvelle-chose");

/// Les couleurs des signes du croquis.
const VERT: Color = [0x3C, 0xB4, 0x5A, 255];
const ROUGE: Color = [0xE0, 0x46, 0x46, 255];
const VIOLET: Color = [0xA0, 0x60, 0xE8, 255];
const CYAN: Color = [0x2C, 0xB5, 0xB0, 255];
const BLEU: Color = [0x4A, 0x8C, 0xF0, 255];
const ORANGE: Color = [0xF0, 0x8C, 0x1E, 255];
/// Les surligneurs des pastilles : primitives, procédures (les choses en orange),
/// et l'encre de leur texte.
const GRIS: Color = [0xC8, 0xC8, 0xC8, 255];
const JAUNE: Color = [0xF2, 0xD5, 0x2C, 255];
const ENCRE: Color = [0x1E, 0x1E, 0x1E, 255];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Signe {
    Ajoute,
    Retire,
    Garde,
    /// Le OU exclusif.
    Exclut,
}

impl Signe {
    fn de(genre: &str) -> Signe {
        match genre {
            "subtract" => Signe::Retire,
            "intersect" => Signe::Garde,
            "xor" => Signe::Exclut,
            _ => Signe::Ajoute,
        }
    }
    /// L'opération booléenne de ce signe.
    fn genre(self) -> &'static str {
        match self {
            Signe::Ajoute => "union",
            Signe::Retire => "subtract",
            Signe::Garde => "intersect",
            Signe::Exclut => "xor",
        }
    }
    /// Pour le pilote : + - &.
    fn lire(s: &str) -> Result<Signe, String> {
        match s {
            "+" => Ok(Signe::Ajoute),
            "-" | "−" => Ok(Signe::Retire),
            "&" => Ok(Signe::Garde),
            "^" | "|" | "‖" => Ok(Signe::Exclut),
            _ => Err(format!("« {s} » : un signe + - & ou ^")),
        }
    }
    fn texte(self) -> &'static str {
        match self {
            Signe::Ajoute => "+",
            Signe::Retire => "−",
            Signe::Garde => "&",
            Signe::Exclut => "‖",
        }
    }
    fn couleur(self) -> Color {
        match self {
            Signe::Ajoute => VERT,
            Signe::Retire => ROUGE,
            Signe::Garde => VIOLET,
            Signe::Exclut => CYAN,
        }
    }
    fn icone(self) -> Icon {
        match self {
            Signe::Ajoute => Icon::SignePlus,
            Signe::Retire => Icon::SigneMoins,
            Signe::Garde => Icon::SigneEt,
            Signe::Exclut => Icon::SigneOu,
        }
    }
}

/// Une ligne d'une recette ; `etape` : l'étape de l'arbre qu'elle montre ; `par` :
/// l'opération dont la ligne est l'opérande b (aucune pour le départ d'une chose).
#[derive(Clone, Debug)]
pub(super) enum Ligne {
    Primitive { signe: Signe, etape: usize, par: Option<usize> },
    Chose { signe: Signe, chose: usize, etape: usize, par: Option<usize> },
    /// 0 : déplacer, 1 : tourner, 2 : mettre à l'échelle.
    Transformation { genre: usize, valeurs: [f64; 3], etape: usize },
    Repetition { etape: usize },
}

impl Ligne {
    fn etape(&self) -> usize {
        match self {
            Ligne::Primitive { etape, .. } | Ligne::Chose { etape, .. } | Ligne::Transformation { etape, .. } | Ligne::Repetition { etape } => *etape,
        }
    }
    /// Ce que choisit un toucher sur la ligne.
    fn choix(&self, a: &Arbre, verse: usize) -> LigneChoisie {
        let id = |i: usize| a.etapes[i].id.clone();
        let partie = match self {
            Ligne::Primitive { par, .. } | Ligne::Chose { par, .. } => Partie::Operande(par.map(id)),
            Ligne::Transformation { genre, .. } => Partie::Transformation(*genre),
            Ligne::Repetition { .. } => Partie::Repetition,
        };
        LigneChoisie { verse, etape: id(self.etape()), partie }
    }
}

/// Ce que désigne une ligne choisie, au-delà de son étape.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Partie {
    /// Le titre d'une chose : la chose entière (son étape).
    Titre,
    /// Une primitive ou une chose utilisée ; l'opération dont elle est le b.
    Operande(Option<String>),
    Transformation(usize),
    Repetition,
}

/// La ligne choisie dans les cellules Recette d'un verse. Elle ne vaut que tant
/// que l'étape choisie du verse est la sienne : une autre cellule (Étapes,
/// Modeleur) qui choisit une autre étape la fait oublier.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct LigneChoisie {
    pub verse: usize,
    pub etape: String,
    pub partie: Partie,
}

/// Le menu ouvert sous la ligne choisie.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum MenuRecette {
    /// Le bloc d'ajout d'une ligne, à la fin de la chose (sous son titre), avant
    /// ou après la ligne choisie (déplié sous elle) ; et ce qui y est déplié.
    Ajout(Ou, Option<Depli>),
    /// Confirmer un retrait qui enlève ces choses.
    Retirer(Vec<String>),
    /// Une nouvelle chose : par quelle primitive commence-t-elle ?
    Nouvelle,
}

/// Où s'ajoute une ligne : à la fin de la chose (son titre), avant ou après la
/// ligne choisie.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ou {
    Fin,
    Avant,
    Apres,
}

/// Ce qui est déplié dans le bloc d'ajout : une opération (son signe), ou les
/// transformations.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Depli {
    Signe(Signe),
    Transformer,
}

/// Ce que le bloc d'ajout ajoute : une opération et son opérande, une
/// transformation (0 déplacer, 1 tourner, 2 échelle), une répétition.
pub(super) enum Quoi {
    Operation(Signe, Autre),
    Transformation(usize),
    Repetition,
}

/// Un geste du mode Recette, de l'écran ou du pilote.
pub(super) enum GesteRecette {
    Choisir(Option<LigneChoisie>),
    Menu(Option<MenuRecette>),
    /// Changer le signe de la ligne choisie.
    Signe(Signe),
    /// À la fin de la chose choisie (son titre) : une ligne, une transformation
    /// (0 déplacer, 1 tourner, 2 échelle), une répétition.
    Ajouter(Signe, Autre),
    Transformer(usize),
    Repeter,
    /// Une ligne neuve avant (faux) ou après (vrai) la ligne choisie.
    Inserer(bool, Quoi),
    /// Retirer la ligne choisie, ou supprimer la chose libre choisie (son titre) ;
    /// sans confirmation, un retrait qui enlève des choses ouvre d'abord le menu
    /// Retirer.
    Retirer { confirme: bool },
    /// Une nouvelle chose libre, qui commence par une primitive ou une procédure.
    Nouvelle(Autre),
    /// L'étape `procedure` (son id) : un paramètre prend une valeur ; son unité.
    ValeurProcedure(String, String, String),
    Unite(String, f64),
    /// L'étape `procedure` (son id) : sa procédure reprend la version de la
    /// bibliothèque.
    MettreAJour(String),
    /// L'étape `procedure` (son id) : la copie du profil (son id) gardée dans la
    /// brique reprend la version de la bibliothèque.
    MajProfil(String, String),
    /// L'étape `procedure` (son id) : la copie du réseau (son id) gardée dans la
    /// brique reprend la version de la bibliothèque.
    MajReseau(String, String),
    /// L'étape `maillage` (son id) : la copie du maillage (son id) gardée dans
    /// la brique reprend la version de la bibliothèque (6.10).
    MajMaillage(String, String),
    /// Une ligne qui utilise une chose : choisir le titre de cette chose.
    VoirChose,
    /// Choisir le titre de la chose (son étape), et l'amener à l'écran.
    Voir(String),
    /// Prendre la chose choisie (son titre) pour racine de la brique.
    Racine,
    /// Dissoudre la chose au départ (la ligne choisie) dans celle qui l'emploie.
    Dissoudre,
    /// Envelopper la primitive ou la procédure de la ligne choisie dans une
    /// chose neuve (3.40).
    Envelopper,
    /// Une copie indépendante et libre de la chose choisie (son titre).
    Dupliquer,
    /// Exporter la chose (son étape), pas la racine, vers une brique neuve du
    /// catalogue (7.00).
    Exporter(String),
    /// Monter (vrai) ou descendre la ligne choisie d'un cran dans sa chose.
    Deplacer(bool),
    /// L'aspect d'une primitive (son étape), sinon de toute la brique ; vide :
    /// aucun.
    Aspect(Option<String>, String),
    /// Déplier ou replier la liste des aspects d'une primitive (son étape), sinon
    /// de toute la brique.
    DeplierAspect(Option<String>),
    /// Orienter (vrai) ou centrer l'étape (son id) sur le repère de rang k de la
    /// métrologie (3.00).
    Repere(String, usize, bool),
}

/// Le sélecteur d'aspect : « Aspect : <nom> » et sa pastille, une ligne qui déplie
/// ou replie la liste des aspects (« aucun » d'abord, celui en place en
/// accent). Rend `Some(None)` au toucher de la ligne, `Some(Some(id))` à celui
/// d'un aspect de la liste (vide : aucun).
/// Une ligne de l'atelier, comme celles du sélecteur d'aspect : une icône dans sa
/// couleur à la place de la pastille, le libellé ; surlignée si elle est dépliée.
fn ligne_icone(cx: &mut Cx, b: &mut Body, id: Id, texte: &str, icone: Icon, couleur: Color, ouverte: bool) -> bool {
    let (dp, y0) = (cx.dp, b.y);
    let touche = cx.ligne_serree(b, id, texte, Some([0, 0, 0, 0]), ouverte);
    cx.icon(Rect::new(b.x - 2.0 * dp, (y0 + b.y) / 2.0 - 11.0 * dp, 22.0 * dp, 22.0 * dp), icone, couleur);
    touche
}

/// Le bloc d'ajout d'une ligne : Union, Soustraction, Intersection (dépliées :
/// primitive, procédure, chose), Transformation (dépliée : déplacer, tourner,
/// échelle), Répéter. `haut` : la chose où la ligne s'ajoute, pour qu'aucune chose
/// qui l'utilise ne s'y ajoute (une boucle). Rend le nouveau dépli au toucher d'une
/// ligne repliable, et ce qu'il faut ajouter.
#[allow(clippy::too_many_arguments)]
/// Les maillages de la bibliothèque, et l'origine où les placer (5.70) ; les
/// briques que montrent seules les autres verses (7.30).
type Maillages<'a> = (&'a [Arc<crate::maille::Maille>], crate::import::Origine, &'a [(String, Arc<Arbre>, String)]);

#[allow(clippy::too_many_arguments)]
fn bloc_ajout(cx: &mut Cx, b: &mut Body, id: Id, ouvert: Option<Depli>, a: &Arbre, choses: &[Chose], haut: &str, bibliotheque: &[crate::procedure::Procedure], maillages: Maillages) -> (Option<Option<Depli>>, Option<Quoi>) {
    let lien = |k: usize| sub_id(id, k);
    let (mut depli, mut quoi) = (None, None);
    for (k, (sg, t)) in [(Signe::Ajoute, "Union"), (Signe::Retire, "Soustraction"), (Signe::Garde, "Intersection"), (Signe::Exclut, "Exclusion")].into_iter().enumerate() {
        let o = ouvert == Some(Depli::Signe(sg));
        if ligne_icone(cx, b, lien(10 + k), t, sg.icone(), sg.couleur(), o) {
            depli = Some(if o { None } else { Some(Depli::Signe(sg)) });
        }
        if !o {
            continue;
        }
        cx.note(b, "primitive :");
        let l: Vec<&str> = structure::PRIMITIVES.iter().map(|g| structure::libelle(g)).collect();
        if let Some(k) = cx.liens_serres(b, lien(0), &l) {
            quoi = Some(Quoi::Operation(sg, Autre::Primitive(structure::PRIMITIVES[k].into())));
        }
        if !bibliotheque.is_empty() {
            cx.note(b, "procédure :");
            let l: Vec<&str> = bibliotheque.iter().map(|p| p.nom.as_str()).collect();
            if let Some(k) = cx.liens_serres(b, lien(3), &l) {
                quoi = Some(Quoi::Operation(sg, Autre::Procedure(Arc::new(bibliotheque[k].clone()))));
            }
        }
        // Les maillages de la bibliothèque, ouverts ou fermés (5.70)
        if !maillages.0.is_empty() {
            cx.note(b, &format!("maillage (origine {}) :", maillages.1.nom()));
            let l: Vec<&str> = maillages.0.iter().map(|m| m.nom.as_str()).collect();
            if let Some(k) = cx.liens_serres(b, lien(5), &l) {
                quoi = Some(Quoi::Operation(sg, Autre::Maillage(maillages.0[k].clone(), maillages.1)));
            }
        }
        // Les briques seules des autres verses (7.30) : leur recette copiée
        if !maillages.2.is_empty() {
            cx.note(b, "brique :");
            let l: Vec<&str> = maillages.2.iter().map(|x| x.0.as_str()).collect();
            if let Some(k) = cx.liens_serres(b, lien(6), &l) {
                quoi = Some(Quoi::Operation(sg, Autre::Brique(maillages.2[k].0.clone(), maillages.2[k].1.clone())));
            }
        }
        // Pas de boucle : rien de ce qui utilise déjà la chose
        let interdites = structure::ascendants(a, haut);
        let cibles: Vec<(String, String)> = choses
            .iter()
            .enumerate()
            .map(|(n, c)| (n, &a.etapes[c.etape]))
            .filter(|(_, e)| !interdites.contains(&e.id))
            .map(|(n, e)| (format!("{}.\u{a0}{}", n + 1, nom(e)), e.id.clone()))
            .collect();
        if cibles.is_empty() {
            cx.note(b, "chose : aucune ne peut s'ajouter ici sans boucle.");
        } else {
            cx.note(b, "chose :");
            let l: Vec<&str> = cibles.iter().map(|c| c.0.as_str()).collect();
            if let Some(k) = cx.liens_serres(b, lien(1), &l) {
                quoi = Some(Quoi::Operation(sg, Autre::Etape(cibles[k].1.clone())));
            }
        }
    }
    // Les transformations, repliées derrière une ligne
    let o = ouvert == Some(Depli::Transformer);
    if ligne_icone(cx, b, lien(20), "Transformation", Icon::Deplacer, BLEU, o) {
        depli = Some(if o { None } else { Some(Depli::Transformer) });
    }
    if o {
        if let Some(k) = cx.liens_serres(b, lien(4), &["Déplacer", "Tourner", "Échelle"]) {
            quoi = Some(Quoi::Transformation(k));
        }
    }
    if ligne_icone(cx, b, lien(21), "Répéter", Icon::Repeter, BLEU, false) {
        quoi = Some(Quoi::Repetition);
    }
    (depli, quoi)
}

/// La rangée « Insérer » (« Ajouter » après la dernière étape) de la ligne
/// choisie d'une chose, hors de son étape, et son bloc
/// d'ajout quand elle est dépliée : au-dessus de la ligne pour insérer avant elle
/// (sauf au départ, où rien ne s'insère), sous son atelier pour insérer après ;
/// pour une chose choisie par son titre, « Ajouter » après sa dernière étape.
/// Posée en (x, largeur, y) ; rend le bas.
#[allow(clippy::too_many_arguments)]
fn rangee_ajout(cx: &mut Cx, b: &mut Body, (x, w, y): (f32, f32, f32), ou: Ou, f: CelluleId, menu: Option<&MenuRecette>, s: &LigneChoisie, a: &Arbre, choses: &[Chose], bibliotheque: &[crate::procedure::Procedure], maillages: Maillages, geste: &mut Option<GesteRecette>) -> f32 {
    // La chose et le libellé : « Insérer » entre deux étapes, « Ajouter » après
    // la dernière
    let (haut, texte) = if ou == Ou::Fin {
        (s.etape.clone(), "Ajouter")
    } else {
        let Some((c, j)) = choses.iter().find_map(|c| c.lignes.iter().position(|l| l.choix(a, s.verse) == *s).map(|j| (c, j))) else { return y };
        if ou == Ou::Avant && j == 0 {
            return y;
        }
        (a.etapes[c.etape].id.clone(), if ou == Ou::Apres && j + 1 == c.lignes.len() { "Ajouter" } else { "Insérer" })
    };
    let (dp, couleur) = (cx.dp, cx.couleurs().texte);
    let base = sub_id(ATELIER, 6_000_000 + f as usize * 4 + ou as usize);
    let garde = (b.x, b.w, b.y);
    (b.x, b.w, b.y) = (x, w, y);
    let ouvert = match menu {
        Some(MenuRecette::Ajout(o, d)) if *o == ou => Some(*d),
        _ => None,
    };
    if ligne_icone(cx, b, sub_id(base, 100), texte, Icon::SignePlus, couleur, ouvert.is_some()) {
        *geste = Some(GesteRecette::Menu(if ouvert.is_some() { None } else { Some(MenuRecette::Ajout(ou, None)) }));
    }
    if let Some(d) = ouvert {
        // Le bloc, en retrait sous sa rangée
        (b.x, b.w) = (x + 14.0 * dp, w - 14.0 * dp);
        let (depli, quoi) = bloc_ajout(cx, b, base, d, a, choses, &haut, bibliotheque, maillages);
        if let Some(d) = depli {
            *geste = Some(GesteRecette::Menu(Some(MenuRecette::Ajout(ou, d))));
        }
        if let Some(q) = quoi {
            *geste = Some(match (ou, q) {
                (Ou::Fin, Quoi::Operation(sg, x)) => GesteRecette::Ajouter(sg, x),
                (Ou::Fin, Quoi::Transformation(t)) => GesteRecette::Transformer(t),
                (Ou::Fin, Quoi::Repetition) => GesteRecette::Repeter,
                (_, q) => GesteRecette::Inserer(ou == Ou::Apres, q),
            });
        }
    }
    let bas = b.y + 2.0 * dp;
    (b.x, b.w, b.y) = garde;
    bas
}

/// Le sélecteur de signe d'une ligne : + − & ‖ en rangée, le signe en place
/// entre crochets d'accent. Rend le signe touché, s'il n'est pas déjà en place.
fn selecteur_signe(cx: &mut Cx, b: &mut Body, id: Id, actuel: Option<Signe>) -> Option<Signe> {
    let (dp, c) = (cx.dp, cx.couleurs());
    let (h, w) = (44.0 * dp, 52.0 * dp);
    let mut touche = None;
    for (k, sg) in [Signe::Ajoute, Signe::Retire, Signe::Garde, Signe::Exclut].into_iter().enumerate() {
        let cell = Rect::new(b.x + k as f32 * w, b.y, w, h);
        let k_id = sub_id(id, k);
        let presse = cx.ui.pressed(k_id);
        cx.icon(Rect::new(cell.cx() - 13.0 * dp, cell.cy() - 13.0 * dp, 26.0 * dp, 26.0 * dp), sg.icone(), if presse { c.accent } else { c.texte });
        if actuel == Some(sg) {
            // [ ] autour du signe en place
            let (g, d, haut, bas, bec, ep) = (cell.x + 7.0 * dp, cell.right() - 7.0 * dp, cell.y + 5.0 * dp, cell.bottom() - 5.0 * dp, 7.0 * dp, 2.5 * dp);
            for (x, s) in [(g, 1.0), (d, -1.0)] {
                cx.dl.line([x, haut], [x, bas], ep, c.accent);
                cx.dl.line([x, haut], [x + s * bec, haut], ep, c.accent);
                cx.dl.line([x, bas], [x + s * bec, bas], ep, c.accent);
            }
        }
        if cx.ui.click(k_id, cell, Some(b.id())) && actuel != Some(sg) {
            touche = Some(sg);
        }
    }
    b.y += h + 4.0 * dp;
    touche
}

fn selecteur_aspect(cx: &mut Cx, b: &mut Body, id: Id, aspects: &[(String, String, Color)], actuel: &str, ouvert: bool, serre: bool) -> Option<Option<String>> {
    let (nom, couleur) = aspects.iter().find(|a| a.0 == actuel).map_or(("aucun".to_string(), GRIS_NEUTRE), |a| (a.1.clone(), a.2));
    let mut touche = None;
    let touche_ligne = if serre { cx.ligne_serree(b, sub_id(id, 0), &format!("Aspect : {nom}"), Some(couleur), ouvert) } else { cx.ligne_colonne(b, sub_id(id, 0), &format!("Aspect : {nom}"), Some(couleur), ouvert) };
    if touche_ligne {
        touche = Some(None);
    }
    if ouvert {
        let l: Vec<String> = std::iter::once("aucun".to_string()).chain(aspects.iter().map(|a| a.1.clone())).enumerate().map(|(k, nom)| if (k == 0 && actuel.is_empty()) || (k > 0 && aspects[k - 1].0 == actuel) { format!("[{nom}]") } else { nom }).collect();
        let l: Vec<&str> = l.iter().map(|x| x.as_str()).collect();
        let k = if serre { cx.choix_serres(b, sub_id(id, 1), &l) } else { cx.choix(b, sub_id(id, 1), &l) };
        if let Some(k) = k {
            touche = Some(Some(if k == 0 { String::new() } else { aspects[k - 1].0.clone() }));
        }
    }
    touche
}

pub(super) struct Chose {
    /// L'étape dont elle est le résultat.
    pub etape: usize,
    pub lignes: Vec<Ligne>,
    pub racine: bool,
    /// Rien ne l'utilise : une chose en attente, hors de la brique.
    pub libre: bool,
}

/// Les recettes d'un arbre, les choses utilisées avant celles qui les utilisent (la
/// racine en dernier), et le nombre d'étapes hors de l'arbre. `montrer` (étape,
/// genre) : une transformation montrée même neutre, celle qu'on vient d'ajouter.
pub(super) fn recettes(a: &Arbre, montrer: Option<(usize, usize)>) -> (Vec<Chose>, usize) {
    struct Lecture<'a> {
        a: &'a Arbre,
        rang: HashMap<&'a str, usize>,
        renvoyee: Vec<usize>,
        choses: Vec<Chose>,
        chose_de: HashMap<usize, usize>,
        en_cours: Vec<bool>,
        montrer: Option<(usize, usize)>,
    }
    impl Lecture<'_> {
        fn renvoi(&self, i: usize, cle: &str) -> Option<usize> {
            self.a.etapes[i].renvois.iter().find(|(k, _)| k == cle).and_then(|(_, r)| self.rang.get(r.as_str()).copied())
        }
        fn chose(&mut self, i: usize) -> usize {
            if let Some(&c) = self.chose_de.get(&i) {
                return c;
            }
            let mut lignes = Vec::new();
            self.derouler(i, &mut lignes);
            self.choses.push(Chose { etape: i, lignes, racine: false, libre: false });
            let c = self.choses.len() - 1;
            self.chose_de.insert(i, c);
            c
        }
        /// Les lignes qui produisent le résultat de l'étape `i`.
        fn derouler(&mut self, i: usize, lignes: &mut Vec<Ligne>) {
            // Un arbre bouclé (fichier abîmé) : l'étape est montrée telle quelle
            if std::mem::replace(&mut self.en_cours[i], true) {
                lignes.push(Ligne::Primitive { signe: Signe::Ajoute, etape: i, par: None });
                return;
            }
            let a = self.a;
            let e = &a.etapes[i];
            match e.genre.as_str() {
                "union" | "subtract" | "intersect" | "xor" => {
                    if let Some(x) = self.renvoi(i, "a") {
                        self.base(x, lignes);
                    }
                    if let Some(x) = self.renvoi(i, "b") {
                        let s = Signe::de(&e.genre);
                        self.operande(s, x, i, lignes);
                    }
                }
                "repeat" => {
                    if let Some(x) = self.renvoi(i, "src") {
                        self.base(x, lignes);
                    }
                    lignes.push(Ligne::Repetition { etape: i });
                }
                _ => lignes.push(Ligne::Primitive { signe: Signe::Ajoute, etape: i, par: None }),
            }
            for (genre, v, neutre) in [(0, e.translation, 0.0), (1, e.rotation, 0.0), (2, e.echelle, 1.0)] {
                if v != [neutre; 3] || self.montrer == Some((i, genre)) {
                    lignes.push(Ligne::Transformation { genre, valeurs: v, etape: i });
                }
            }
            self.en_cours[i] = false;
        }
        /// Le départ d'une recette : déroulé sur place, sauf s'il sert ailleurs ou
        /// s'il est marqué comme une chose (`structure::depart_chose`).
        fn base(&mut self, x: usize, lignes: &mut Vec<Ligne>) {
            if structure::depart_chose(&self.a.etapes[x]) {
                if let Some(m) = self.renvoi(x, "a") {
                    let c = self.chose(m);
                    lignes.push(Ligne::Chose { signe: Signe::Ajoute, chose: c, etape: x, par: None });
                    return;
                }
            }
            if self.renvoyee[x] > 1 {
                let c = self.chose(x);
                lignes.push(Ligne::Chose { signe: Signe::Ajoute, chose: c, etape: x, par: None });
            } else {
                self.derouler(x, lignes);
            }
        }
        /// L'opérande b de `par` : une primitive sans transformation reste sur la
        /// ligne.
        fn operande(&mut self, s: Signe, x: usize, par: usize, lignes: &mut Vec<Ligne>) {
            let a = self.a;
            let e = &a.etapes[x];
            let par = Some(par);
            if e.renvois.is_empty() && !transformee(e) && self.renvoyee[x] <= 1 {
                lignes.push(Ligne::Primitive { signe: s, etape: x, par });
            } else {
                let c = self.chose(x);
                lignes.push(Ligne::Chose { signe: s, chose: c, etape: x, par });
            }
        }
    }
    let n = a.etapes.len();
    let rang: HashMap<&str, usize> = a.etapes.iter().enumerate().map(|(i, e)| (e.id.as_str(), i)).collect();
    // Combien de fois chaque étape est renvoyée ; celles que rien n'utilise, hors
    // la racine, sont les choses libres
    let mut renvoyee = vec![0usize; n];
    for e in &a.etapes {
        for (_, r) in &e.renvois {
            if let Some(&j) = rang.get(r.as_str()) {
                renvoyee[j] += 1;
            }
        }
    }
    let racine = rang.get(a.racine.as_str()).copied();
    let libres: Vec<usize> = (0..n).filter(|&i| renvoyee[i] == 0 && Some(i) != racine).collect();
    // Ce que les choses montrées atteignent : le reste (une boucle) est hors
    let mut atteinte = vec![false; n];
    let mut pile: Vec<usize> = libres.iter().copied().chain(racine).collect();
    while let Some(i) = pile.pop() {
        if std::mem::replace(&mut atteinte[i], true) {
            continue;
        }
        pile.extend(a.etapes[i].renvois.iter().filter_map(|(_, r)| rang.get(r.as_str()).copied()));
    }
    let hors = atteinte.iter().filter(|x| !**x).count();
    let mut l = Lecture { a, rang, renvoyee, choses: Vec::new(), chose_de: HashMap::new(), en_cours: vec![false; n], montrer };
    // Les choses libres d'abord, la racine en dernier
    for i in libres {
        let c = l.chose(i);
        l.choses[c].libre = true;
    }
    if let Some(r) = racine {
        let c = l.chose(r);
        l.choses[c].racine = true;
        // Toujours en dernier, même quand une chose libre l'utilise (une ancienne
        // racine) : elle a alors été lue avant celle-ci, et les renvois des lignes
        // vers les choses suivent le déplacement
        let fin = l.choses.len() - 1;
        if c != fin {
            let x = l.choses.remove(c);
            l.choses.push(x);
            let place = |k: usize| if k == c { fin } else if k > c { k - 1 } else { k };
            for ligne in l.choses.iter_mut().flat_map(|ch| ch.lignes.iter_mut()) {
                if let Ligne::Chose { chose, .. } = ligne {
                    *chose = place(*chose);
                }
            }
        }
    }
    (l.choses, hors)
}

/// Un nœud du diagramme de l'arbre : une opération (sa couleur, a, b), une étape
/// à un seul enfant (sa couleur, sa taille relative : une répétition, une
/// transformation), une feuille (primitive, procédure).
enum Noeud {
    Op(Color, Box<Noeud>, Option<Box<Noeud>>),
    Un(Color, f32, Box<Noeud>),
    Feuille(Color),
}

/// Le nœud de l'étape `i`, et ce qu'elle utilise. Les enveloppes et les marqueurs
/// (unions d'un seul opérande) ne se dessinent pas, leurs transformations si ; une
/// chose employée deux fois se dessine à chacune de ses places. `pile` : les
/// étapes en cours (un arbre bouclé s'arrête) ; `budget` : le nombre de nœuds
/// qui reste.
fn noeud(a: &Arbre, rang: &HashMap<&str, usize>, i: usize, pile: &mut Vec<usize>, budget: &mut usize) -> Noeud {
    if pile.contains(&i) || *budget == 0 {
        return Noeud::Feuille(GRIS);
    }
    *budget -= 1;
    pile.push(i);
    let e = &a.etapes[i];
    let r = |k: &str| e.renvois.iter().find(|(x, _)| x == k).and_then(|(_, id)| rang.get(id.as_str()).copied());
    let base = match e.genre.as_str() {
        "union" | "subtract" | "intersect" | "xor" => match (r("a"), r("b")) {
            (Some(x), Some(y)) => {
                let na = noeud(a, rang, x, pile, budget);
                let nb = noeud(a, rang, y, pile, budget);
                Noeud::Op(Signe::de(&e.genre).couleur(), Box::new(na), Some(Box::new(nb)))
            }
            (Some(x), None) | (None, Some(x)) => noeud(a, rang, x, pile, budget),
            (None, None) => Noeud::Feuille(GRIS),
        },
        "repeat" => match r("src") {
            Some(x) => Noeud::Un(BLEU, 1.0, Box::new(noeud(a, rang, x, pile, budget))),
            None => Noeud::Feuille(BLEU),
        },
        "procedure" => Noeud::Feuille(JAUNE),
        _ => Noeud::Feuille(GRIS),
    };
    pile.pop();
    if transformee(e) { Noeud::Un(BLEU, 0.6, Box::new(base)) } else { base }
}

/// Un nœud placé : sa colonne, sa rangée, sa couleur, sa taille relative, ses
/// enfants (indices), et s'il est une feuille.
struct Place {
    col: f32,
    rang: usize,
    couleur: Color,
    taille: f32,
    enfants: Vec<usize>,
    feuille: bool,
}

/// Place `n` à la rangée `rang` : une colonne par feuille, de gauche à droite ;
/// un nœud dans la colonne de son premier enfant (l'opérande a). Rend son indice.
fn placer(n: &Noeud, rang: usize, col: &mut usize, out: &mut Vec<Place>) -> usize {
    let p = match n {
        Noeud::Feuille(c) => {
            *col += 1;
            Place { col: (*col - 1) as f32, rang, couleur: *c, taille: 1.0, enfants: Vec::new(), feuille: true }
        }
        Noeud::Un(c, t, e) => {
            let k = placer(e, rang + 1, col, out);
            Place { col: out[k].col, rang, couleur: *c, taille: *t, enfants: vec![k], feuille: false }
        }
        Noeud::Op(c, x, y) => {
            let ka = placer(x, rang + 1, col, out);
            let mut enfants = vec![ka];
            if let Some(y) = y {
                enfants.push(placer(y, rang + 1, col, out));
            }
            Place { col: out[ka].col, rang, couleur: *c, taille: 1.0, enfants, feuille: false }
        }
    };
    out.push(p);
    out.len() - 1
}

/// Le diagramme de l'arbre de la brique, depuis la racine, à la largeur du corps :
/// l'opérande a descend tout droit, b part à droite puis descend ; la racine en
/// haut à gauche, les feuilles alignées en bas. Ni nom ni toucher : une vue
/// d'ensemble.
fn diagramme(cx: &mut Cx, b: &mut Body, a: &Arbre) {
    let rang: HashMap<&str, usize> = a.etapes.iter().enumerate().map(|(i, e)| (e.id.as_str(), i)).collect();
    let Some(&r) = rang.get(a.racine.as_str()) else { return };
    let (mut pile, mut budget) = (Vec::new(), 4000usize);
    let arbre = noeud(a, &rang, r, &mut pile, &mut budget);
    let (mut col, mut places) = (0usize, Vec::new());
    placer(&arbre, 0, &mut col, &mut places);
    let bas = places.iter().map(|p| p.rang).max().unwrap_or(0);
    let dp = cx.dp;
    let pas_x = (b.w / col.max(1) as f32).min(26.0 * dp);
    let pas_y = (300.0 * dp / (bas + 1) as f32).clamp(8.0 * dp, 20.0 * dp);
    let d = (pas_x * 0.7).min(pas_y * 0.75).clamp(3.0 * dp, 12.0 * dp);
    let (x0, y0) = (b.x + pas_x / 2.0, b.y + d / 2.0 + 4.0 * dp);
    let pos = |p: &Place| [x0 + p.col * pas_x, y0 + if p.feuille { bas } else { p.rang } as f32 * pas_y];
    let branche: Color = [0x6E, 0x76, 0x86, 255];
    let epais = (d * 0.25).max(1.2 * dp);
    for p in &places {
        let [px, py] = pos(p);
        for &k in &p.enfants {
            let [qx, qy] = pos(&places[k]);
            if (qx - px).abs() < 0.5 {
                cx.dl.line([px, py], [qx, qy], epais, branche);
            } else {
                // En équerre : à droite à la hauteur du parent, puis vers le bas
                cx.dl.line([px, py], [qx + epais / 2.0, py], epais, branche);
                cx.dl.line([qx, py], [qx, qy], epais, branche);
            }
        }
    }
    for p in &places {
        let [px, py] = pos(p);
        let t = d * p.taille;
        cx.dl.rrect(Rect::new(px - t / 2.0, py - t / 2.0, t, t), t / 2.0, p.couleur);
    }
    b.y = y0 + bas as f32 * pas_y + d / 2.0 + 8.0 * dp;
}

/// Pour monter (descendre) d'un cran la ligne choisie : le haut de sa chose, ses
/// lignes dans le nouvel ordre, et la place de la ligne ensuite. Le départ ne
/// s'échange qu'avec une union, une intersection ou une exclusion, où l'ordre ne
/// change rien ; une soustraction, une transformation ou une répétition ne
/// commence pas une chose. Une chose qui devient le départ reste une chose
/// (`structure::reecrire_chose` la marque).
fn deplacement(a: &Arbre, choses: &[Chose], s: &LigneChoisie, monter: bool) -> Result<(String, Vec<structure::Pas>, usize), String> {
    use structure::Pas;
    if s.partie == Partie::Titre {
        return Err("choisis une ligne d'une chose".into());
    }
    let (c, j) = choses.iter().find_map(|c| c.lignes.iter().position(|l| l.choix(a, s.verse) == *s).map(|j| (c, j))).ok_or("ligne introuvable")?;
    let k = if monter { j.checked_sub(1).ok_or("la ligne est déjà la première")? } else { j + 1 };
    if k >= c.lignes.len() {
        return Err("la ligne est déjà la dernière".into());
    }
    let id = |i: usize| a.etapes[i].id.clone();
    let mut pas = pas_de(a, c)?;
    let (h, l) = (j.min(k), j.max(k));
    if h == 0 {
        match (&pas[0], &pas[1]) {
            (Pas::Depart(d), Pas::Operation(o, b)) if matches!(a.etape(o).map(|e| e.genre.as_str()), Some("union" | "intersect" | "xor")) => {
                let (d, o, b) = (d.clone(), o.clone(), b.clone());
                pas[0] = Pas::Depart(b);
                pas[1] = Pas::Operation(o, d);
            }
            (_, Pas::Operation(..)) => return Err("une soustraction ne peut pas commencer une chose".into()),
            _ => return Err("une transformation ou une répétition agit sur ce qui précède : elle ne peut pas commencer une chose".into()),
        }
    } else {
        pas.swap(h, l);
    }
    Ok((id(c.etape), pas, k))
}

/// Les lignes de la chose `c`, en pas de réécriture (voir `structure::reecrire_chose`).
fn pas_de(a: &Arbre, c: &Chose) -> Result<Vec<structure::Pas>, String> {
    use structure::Pas;
    let id = |i: usize| a.etapes[i].id.clone();
    let mut pas = Vec::with_capacity(c.lignes.len());
    for (n, l) in c.lignes.iter().enumerate() {
        pas.push(match l {
            Ligne::Primitive { par: None, etape, .. } | Ligne::Chose { par: None, etape, .. } if n == 0 => Pas::Depart(id(*etape)),
            Ligne::Primitive { par: Some(p), etape, .. } | Ligne::Chose { par: Some(p), etape, .. } => Pas::Operation(id(*p), id(*etape)),
            Ligne::Transformation { genre, valeurs, .. } => Pas::Transformation(*genre, *valeurs),
            Ligne::Repetition { etape } => Pas::Repetition(id(*etape)),
            _ => return Err("cette chose ne se réordonne pas (un départ au milieu de ses lignes)".into()),
        });
    }
    Ok(pas)
}

fn nom(e: &Etape) -> String {
    if e.nom.is_empty() { e.id.clone() } else { e.nom.clone() }
}

/// Le libellé et la ligne de valeurs d'une ligne de recette.
fn textes(a: &Arbre, choses: &[Chose], l: &Ligne) -> (String, String) {
    let (libelle, valeurs) = textes_seuls(a, choses, l);
    // Le chanfrein de la jonction, porté par l'union qui ajoute la ligne
    let jonction = match l {
        Ligne::Primitive { par: Some(p), .. } | Ligne::Chose { par: Some(p), .. } => a.etapes.get(*p).filter(|o| o.genre == "union").and_then(|o| o.nombre("chanfrein")).filter(|&d| d > 0.0),
        _ => None,
    };
    match jonction {
        Some(d) => (libelle, format!("{valeurs} · jonction {}", fr(d))),
        None => (libelle, valeurs),
    }
}

fn textes_seuls(a: &Arbre, choses: &[Chose], l: &Ligne) -> (String, String) {
    match l {
        // Leur nature est dans la pastille (voir `pastille`)
        Ligne::Primitive { etape, .. } => {
            let e = &a.etapes[*etape];
            (nom(e), if e.genre == "procedure" { valeurs_procedure(a, e) } else { resume_etape(a, e) })
        }
        Ligne::Chose { chose, .. } => {
            let e = &a.etapes[choses[*chose].etape];
            (nom(e), format!("{} ligne{}", choses[*chose].lignes.len(), if choses[*chose].lignes.len() > 1 { "s" } else { "" }))
        }
        Ligne::Transformation { genre, valeurs, .. } => {
            let deg = if *genre == 1 { "°" } else { "" };
            let v = (0..3).map(|k| format!("{} {}{deg}", ["x", "y", "z"][k], fin(valeurs[k]))).collect::<Vec<_>>().join(" · ");
            (["transl.", "rot.", "éch."][*genre].to_string(), v)
        }
        Ligne::Repetition { etape } => ("répéter".to_string(), resume_etape(a, &a.etapes[*etape])),
    }
}

/// La pastille d'une ligne, surlignée à la couleur de sa famille : « chose »
/// (orange), le genre d'une primitive (gris), le nom d'une procédure (jaune).
fn pastille(a: &Arbre, l: &Ligne) -> Option<(String, Color)> {
    match l {
        Ligne::Chose { .. } => Some(("chose".into(), ORANGE)),
        Ligne::Primitive { etape, .. } => {
            let e = &a.etapes[*etape];
            if e.genre == "procedure" {
                let n = a.procedure(&e.procedure).map_or(e.procedure.as_str(), |p| p.nom.as_str());
                // L'initiale en minuscule, comme les genres : « tige filetée », « vis ISO »
                let mut c = n.chars();
                let n = c.next().map_or(String::new(), |x| x.to_lowercase().chain(c).collect());
                Some((n, JAUNE))
            } else {
                Some((genre_fr(&e.genre).to_string(), GRIS))
            }
        }
        _ => None,
    }
}

fn signe_de(l: &Ligne) -> (Icon, Color, &'static str) {
    match l {
        Ligne::Primitive { signe, .. } | Ligne::Chose { signe, .. } => (signe.icone(), signe.couleur(), signe.texte()),
        Ligne::Transformation { genre, .. } => ([Icon::Deplacer, Icon::Tourner, Icon::Echelle][*genre], BLEU, ""),
        Ligne::Repetition { .. } => (Icon::Repeter, BLEU, ""),
    }
}


/// Vrai si retirer la ligne choisie détache une chose, qui reste libre : un
/// opérande qui est une chose (une opération, ou une primitive transformée), et
/// non une primitive écrite sur la ligne.
fn detache(a: &Arbre, s: &LigneChoisie) -> bool {
    matches!(s.partie, Partie::Operande(Some(_))) && a.etape(&s.etape).is_some_and(|e| !e.renvois.is_empty() || transformee(e))
}

/// Retire de l'arbre la ligne choisie ; une chose qu'elle utilisait est détachée,
/// libre.
fn retrait(a: &mut Arbre, s: &LigneChoisie) -> Result<(), String> {
    match &s.partie {
        Partie::Operande(Some(p)) => structure::replier(a, p, "a", detache(a, s)),
        Partie::Repetition => structure::replier(a, &s.etape, "src", false),
        Partie::Transformation(g) => structure::neutraliser(a, &s.etape, *g),
        Partie::Operande(None) => Err("c'est le départ de la chose : il ne se retire pas".into()),
        Partie::Titre if structure::libre(a, &s.etape) => structure::supprimer(a, &s.etape).map(|_| ()),
        Partie::Titre => Err("une chose se retire par la ligne qui l'utilise".into()),
    }
}

/// Les champs et les gestes de la ligne choisie (`ligne` ; aucune : le titre de la
/// chose), dessinés sous elle dans la colonne `x`, `w`, à partir de `y`. Renvoie
/// le bas de ce qui est dessiné.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn atelier(cx: &mut Cx, b: &mut Body, (x, w, y): (f32, f32, f32), saisie: &mut Option<Saisie>, clavier: &mut Clavier, nouvelle: &mut Option<Saisie>, geste: &mut Option<GesteRecette>, menu: Option<&MenuRecette>, f: CelluleId, a: &Arbre, choses: &[Chose], s: &LigneChoisie, ligne: Option<&Ligne>, libre: bool, aspects: &[(String, String, Color)], aspect_ouvert: Option<&str>, bibliotheque: &[crate::procedure::Procedure], profils: &[Arc<crate::profil::Profil>], reseaux: &[Arc<crate::reseau::Reseau>], maillages: &[Arc<crate::maille::Maille>], reperes: &[String]) -> f32 {
    let Some(et) = a.etape(&s.etape) else { return y };
    let dp = cx.dp;
    let garde = (b.x, b.w, b.y);
    (b.x, b.w, b.y) = (x, w, y + 4.0 * dp);
    // Une ligne qui utilise une chose : la chose se modifie chez elle (« Voir la
    // chose »), même quand son étape est une primitive (une forme transformée)
    let de_chose = matches!(ligne, Some(Ligne::Chose { .. }));
    // Les champs
    let vecteur = |t: usize| (0..3).map(|i| Champ::Vecteur(t, i)).collect::<Vec<_>>();
    let rangees: Vec<(String, Vec<Champ>)> = match &s.partie {
        // Le nom d'une chose se modifie dans son titre
        Partie::Titre => Vec::new(),
        Partie::Operande(_) if de_chose => Vec::new(),
        // Une procédure : ses paramètres viennent après
        Partie::Operande(_) if et.genre == "procedure" => vec![("nom".into(), vec![Champ::Nom])],
        Partie::Operande(_) if et.renvois.is_empty() => {
            // Une primitive : ses paramètres ; ses transformations ont leurs lignes
            let mut l = lignes_champs(et);
            l.truncate(l.len().saturating_sub(3));
            l
        }
        Partie::Operande(_) => Vec::new(),
        Partie::Transformation(g) => vec![(["déplacer", "tourner", "échelle"][*g].into(), vecteur(*g))],
        Partie::Repetition => vec![("× n".into(), vec![Champ::Nombre("n".into())]), ("pas".into(), ["dx", "dy", "dz"].iter().map(|k| Champ::Nombre(k.to_string())).collect()), ("tour".into(), ["rx", "ry", "rz"].iter().map(|k| Champ::Nombre(k.to_string())).collect())],
    };
    for (k, (libelle, champs)) in rangees.into_iter().enumerate() {
        let champs = champs.into_iter().map(|c| {
            let v = valeur_champ(et, &c);
            (c, v)
        });
        rangee_champs(cx, b, saisie, clavier, nouvelle, |j| sub_id(CHAMPS_RECETTE, (f as usize * 100 + k) * 4 + j), &libelle, champs.collect(), s.verse, &et.id);
    }
    // Un maillage : sa copie face à la bibliothèque, sa mise à jour (6.10)
    if matches!(s.partie, Partie::Operande(_)) && et.genre == "maillage" && !de_chose {
        let lien = |k: usize| sub_id(ATELIER, 1_000_000 + f as usize * 1000 + k);
        match (a.maillage(&et.maillage), maillages.iter().find(|m| m.id == et.maillage)) {
            (Some(copie), Some(neuf)) if !neuf.meme_que(copie) => {
                cx.note(b, &format!("« {} » a changé dans la bibliothèque ({} triangles, la brique en garde {}).", neuf.nom, neuf.triangles.len(), copie.triangles.len()));
                if cx.liens_serres(b, lien(700), &["Mettre à jour le maillage"]).is_some() {
                    *geste = Some(GesteRecette::MajMaillage(et.id.clone(), et.maillage.clone()));
                }
            }
            (Some(_), Some(neuf)) => cx.note(b, &format!("Maillage « {} » à jour de la bibliothèque.", neuf.nom)),
            (Some(copie), None) => cx.note(b, &format!("« {} » ({}) n'est plus dans la bibliothèque ; la brique en garde la copie.", copie.source, et.maillage)),
            (None, _) => cx.note(b, &format!("Maillage {} absent.", et.maillage)),
        }
    }
    // Les paramètres d'une procédure, son unité, sa mise à jour
    if matches!(s.partie, Partie::Operande(_)) && et.genre == "procedure" && !de_chose {
        let lien = |k: usize| sub_id(ATELIER, 1_000_000 + f as usize * 1000 + k);
        match a.procedure(&et.procedure) {
            None => cx.note(b, &format!("Procédure {} absente de la brique.", et.procedure)),
            Some(p) => {
                if !p.description.is_empty() {
                    cx.note(b, &p.description);
                }
                let actuelles: HashMap<String, String> = et.valeurs.iter().cloned().collect();
                let toutes = crate::procedure::valeurs(p, &actuelles);
                for (j, (x, (_, v))) in p.parametres.iter().zip(toutes.iter().cloned()).enumerate() {
                    if !crate::procedure::actif(x, &toutes) {
                        continue;
                    }
                    match &x.genre {
                        crate::procedure::Genre::Choix(l) => {
                            cx.note(b, &if x.aide.is_empty() { format!("{} :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                            let t: Vec<String> = l.iter().map(|c| if *c == v { format!("[{c}]") } else { c.clone() }).collect();
                            if let Some(k) = cx.choix_serres(b, lien(10 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                                *geste = Some(GesteRecette::ValeurProcedure(et.id.clone(), x.nom.clone(), l[k].clone()));
                            }
                        }
                        crate::procedure::Genre::Profil => {
                            cx.note(b, &if x.aide.is_empty() { format!("{} (profil) :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                            if !profils.iter().any(|q| q.id == v) {
                                cx.note(b, &match a.profil(&v) {
                                    Some(q) => format!("« {} » ({v}) n'est plus dans la bibliothèque ; la brique en garde la copie.", q.nom),
                                    None => format!("Profil {v} absent."),
                                });
                            }
                            let t: Vec<String> = profils.iter().map(|q| if q.id == v { format!("[{}]", q.nom) } else { q.nom.clone() }).collect();
                            if let Some(k) = cx.choix_serres(b, lien(10 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                                *geste = Some(GesteRecette::ValeurProcedure(et.id.clone(), x.nom.clone(), profils[k].id.clone()));
                            }
                            // La bibliothèque en a une autre version
                            if let (Some(copie), Some(neuf)) = (a.profil(&v), profils.iter().find(|q| q.id == v)) {
                                if copie != neuf.as_ref() {
                                    cx.note(b, "Ce profil a changé dans la bibliothèque.");
                                    if cx.liens_serres(b, lien(500 + j), &["Mettre à jour le profil"]).is_some() {
                                        *geste = Some(GesteRecette::MajProfil(et.id.clone(), v.clone()));
                                    }
                                }
                            }
                        }
                        crate::procedure::Genre::Reseau => {
                            cx.note(b, &if x.aide.is_empty() { format!("{} (réseau) :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                            if !reseaux.iter().any(|q| q.id == v) {
                                cx.note(b, &match a.reseau(&v) {
                                    Some(q) => format!("« {} » ({v}) n'est plus dans la bibliothèque ; la brique en garde la copie.", q.nom),
                                    None => format!("Réseau {v} absent."),
                                });
                            }
                            let t: Vec<String> = reseaux.iter().map(|q| if q.id == v { format!("[{}]", q.nom) } else { q.nom.clone() }).collect();
                            if let Some(k) = cx.choix_serres(b, lien(10 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                                *geste = Some(GesteRecette::ValeurProcedure(et.id.clone(), x.nom.clone(), reseaux[k].id.clone()));
                            }
                            // La bibliothèque en a une autre version
                            if let (Some(copie), Some(neuf)) = (a.reseau(&v), reseaux.iter().find(|q| q.id == v)) {
                                if copie != neuf.as_ref() {
                                    cx.note(b, "Ce réseau a changé dans la bibliothèque.");
                                    if cx.liens_serres(b, lien(500 + j), &["Mettre à jour le réseau"]).is_some() {
                                        *geste = Some(GesteRecette::MajReseau(et.id.clone(), v.clone()));
                                    }
                                }
                            }
                        }
                        _ => {
                            rangee_champs(cx, b, saisie, clavier, nouvelle, |k| sub_id(CHAMPS_RECETTE, (f as usize * 100 + 60 + j.min(39)) * 4 + k), &x.nom, vec![(Champ::ValeurProcedure(j), v.replace('.', ","))], s.verse, &et.id);
                            if !x.aide.is_empty() {
                                cx.note(b, &x.aide);
                            }
                        }
                    }
                }
                // L'unité, en base 10
                let u = et.nombre("unite").unwrap_or(p.echelle);
                let clair = |x: f64| format!("{x}").replace('.', ",");
                cx.note(b, &format!("Unité : 1 mm du script = {} unité", clair(u)));
                let t: Vec<String> = crate::procedure::ECHELLES.iter().map(|e| if (e - u).abs() < 1e-12 { format!("[×{}]", clair(*e)) } else { format!("×{}", clair(*e)) }).collect();
                if let Some(k) = cx.choix_serres(b, lien(1), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    *geste = Some(GesteRecette::Unite(et.id.clone(), crate::procedure::ECHELLES[k]));
                }
                // La bibliothèque en a une autre version
                if bibliotheque.iter().any(|x| x.id == p.id && !crate::procedure::meme_texte(&x.texte, &p.texte)) {
                    cx.note(b, "Une version plus récente est dans la bibliothèque.");
                    if cx.liens_serres(b, lien(2), &["Mettre à jour"]).is_some() {
                        *geste = Some(GesteRecette::MettreAJour(et.id.clone()));
                    }
                }
            }
        }
    }
    // L'aspect d'une primitive
    if matches!(s.partie, Partie::Operande(_)) && et.renvois.is_empty() && !aspects.is_empty() && !de_chose {
        match selecteur_aspect(cx, b, sub_id(ATELIER, f as usize * 16 + 9), aspects, &et.aspect, aspect_ouvert == Some(et.id.as_str()), true) {
            Some(Some(x)) => *geste = Some(GesteRecette::Aspect(Some(et.id.clone()), x)),
            Some(None) => *geste = Some(GesteRecette::DeplierAspect(Some(et.id.clone()))),
            None => {}
        }
    }
    // Le chanfrein de la jonction : un paramètre de l'union qui ajoute la ligne
    if let Partie::Operande(Some(p)) = &s.partie {
        if let Some(op) = a.etape(p).filter(|o| o.genre == "union") {
            for (k, (libelle, cle)) in [("jonction", "chanfrein"), ("segs jonc.", "segs_chanfrein")].into_iter().enumerate() {
                let c = Champ::Nombre(cle.into());
                let v = valeur_champ(op, &c);
                rangee_champs(cx, b, saisie, clavier, nouvelle, |j| sub_id(CHAMPS_RECETTE, (f as usize * 100 + 50 + k) * 4 + j), libelle, vec![(c, v)], s.verse, &op.id);
            }
        }
    }
    // Les repères de la métrologie (3.00) : orienter l'axe Z de l'étape (son
    // origine reste en place), ou centrer son origine
    if !de_chose && !reperes.is_empty() && s.partie != Partie::Repetition {
        let lien_r = |k: usize| sub_id(ATELIER, 2_000_000 + f as usize * 1000 + k);
        let noms: Vec<&str> = reperes.iter().map(|x| x.as_str()).collect();
        cx.note(b, "Orienter Z selon :");
        if let Some(k) = cx.liens_serres(b, lien_r(0), &noms) {
            *geste = Some(GesteRecette::Repere(et.id.clone(), k, true));
        }
        cx.note(b, "Centrer l'origine sur :");
        if let Some(k) = cx.liens_serres(b, lien_r(100), &noms) {
            *geste = Some(GesteRecette::Repere(et.id.clone(), k, false));
        }
    }
    // Les gestes, ou le menu ouvert
    let lien = |k: usize| sub_id(ATELIER, f as usize * 16 + k);
    match menu {
        // Le menu Nouvelle chose s'ouvre dans l'en-tête
        Some(MenuRecette::Nouvelle) => {}
        Some(MenuRecette::Retirer(noms)) => {
            let noms: Vec<String> = noms.iter().map(|x| format!("« {x} »")).collect();
            let verbe = if s.partie == Partie::Titre { "Supprimer la chose" } else { "Retirer la ligne" };
            cx.note(b, &match noms.len() {
                1 => format!("{verbe} enlève la chose {}.", noms[0]),
                n => format!("{verbe} enlève {n} choses : {}.", noms.join(", ")),
            });
            match cx.liens_serres(b, lien(2), &["Confirmer le retrait", "Fermer"]) {
                Some(0) => *geste = Some(GesteRecette::Retirer { confirme: true }),
                Some(_) => *geste = Some(GesteRecette::Menu(None)),
                None => {}
            }
        }
        // Pas de menu, ou les lignes d'ajout (dépliées dans le titre)
        _ => match &s.partie {
            Partie::Titre => {
                // Dupliquer, prendre pour racine, supprimer une chose libre : les
                // icônes du titre. Les emplois de la chose : les choses qui
                // l'utilisent, un œil pour aller à chacune
                let ici = choses.iter().position(|c| a.etapes[c.etape].id == et.id);
                let mut emplois: Vec<usize> = Vec::new();
                let mut n_emplois = 0;
                for (k, c) in choses.iter().enumerate() {
                    for l in &c.lignes {
                        if matches!(l, Ligne::Chose { chose, .. } if Some(*chose) == ici) {
                            n_emplois += 1;
                            if !emplois.contains(&k) {
                                emplois.push(k);
                            }
                        }
                    }
                }
                if n_emplois > 0 {
                    // La légende, alignée sur les rangées (sans le retrait des notes)
                    let (couleur, pale) = (cx.couleurs().texte, cx.couleurs().pale);
                    cx.text_at(b.x, b.y + 11.0 * dp, &format!("{n_emplois} emploi{} :", if n_emplois > 1 { "s" } else { "" }), 13.5, pale);
                    b.y += 22.0 * dp;
                    // Chaque chose, puis son rang dans la recette : « Soustraire 17/17 »
                    for k in emplois {
                        let e = &a.etapes[choses[k].etape];
                        let y0 = b.y;
                        if ligne_icone(cx, b, sub_id(ATELIER, 7_000_000 + f as usize * 1000 + k), &nom(e), Icon::Oeil, couleur, false) {
                            *geste = Some(GesteRecette::Voir(e.id.clone()));
                        }
                        let xr = b.x + 28.0 * dp + cx.measure(&nom(e), 15.0) + 8.0 * dp;
                        if xr < b.x + b.w - 30.0 * dp {
                            cx.text_at(xr, (y0 + b.y) / 2.0, &format!("{}/{}", k + 1, choses.len()), 13.5, pale);
                        }
                    }
                }
                if libre {
                    cx.note(b, "Rien n'utilise cette chose : ajoute-la à une autre (une opération de l'autre, groupe « chose »), ou prends-la pour racine.");
                }
            }
            Partie::Operande(par) => {
                let mut l: Vec<(&str, GesteRecette)> = Vec::new();
                if par.is_some() {
                    let actuel = match ligne {
                        Some(Ligne::Primitive { signe, .. } | Ligne::Chose { signe, .. }) => Some(*signe),
                        _ => None,
                    };
                    if let Some(sg) = selecteur_signe(cx, b, lien(8), actuel) {
                        *geste = Some(GesteRecette::Signe(sg));
                    }
                }
                for (t, m) in [("Monter", true), ("Descendre", false)] {
                    if deplacement(a, choses, s, m).is_ok() {
                        l.push((t, GesteRecette::Deplacer(m)));
                    }
                }
                if matches!(ligne, Some(Ligne::Primitive { .. })) {
                    l.push(("Envelopper dans une chose", GesteRecette::Envelopper));
                }
                if par.is_some() {
                    l.push(("Retirer la ligne", GesteRecette::Retirer { confirme: false }));
                } else {
                    if de_chose && structure::depart_chose(et) {
                        l.push(("Dissoudre la chose", GesteRecette::Dissoudre));
                    }
                    cx.note(b, "Le départ de la chose : les lignes suivantes agissent sur lui.");
                }
                let t: Vec<&str> = l.iter().map(|x| x.0).collect();
                if !t.is_empty() {
                    if let Some(k) = cx.liens_serres(b, lien(5), &t) {
                        *geste = Some(l.swap_remove(k).1);
                    }
                }
            }
            Partie::Transformation(_) | Partie::Repetition => {
                let mut l: Vec<(&str, GesteRecette)> = Vec::new();
                for (t, m) in [("Monter", true), ("Descendre", false)] {
                    if deplacement(a, choses, s, m).is_ok() {
                        l.push((t, GesteRecette::Deplacer(m)));
                    }
                }
                l.push(("Retirer la ligne", GesteRecette::Retirer { confirme: false }));
                let t: Vec<&str> = l.iter().map(|x| x.0).collect();
                if let Some(k) = cx.liens_serres(b, lien(6), &t) {
                    *geste = Some(l.swap_remove(k).1);
                }
            }
        },
    }
    let bas = b.y + 4.0 * dp;
    (b.x, b.w, b.y) = garde;
    bas
}

impl App {
    /// La ligne choisie des cellules Recette du verse `vi`, si l'étape choisie du
    /// verse est toujours la sienne.
    fn choix_recette(&self, vi: usize) -> Option<&LigneChoisie> {
        let choisie = self.verses.get(vi)?.edition.as_ref()?.choisie.as_deref()?;
        self.ligne_recette.as_ref().filter(|s| s.verse == vi && s.etape == choisie)
    }

    /// Les recettes de la copie de travail du verse `vi`, avec la transformation
    /// choisie montrée même neutre.
    fn lire_recettes(&self, vi: usize) -> Option<(Vec<Chose>, usize)> {
        let a = self.verses.get(vi)?.edition.as_ref()?.brique.csg.as_ref()?;
        let montrer = match self.choix_recette(vi) {
            Some(LigneChoisie { etape, partie: Partie::Transformation(g), .. }) => a.etapes.iter().position(|x| &x.id == etape).map(|i| (i, *g)),
            _ => None,
        };
        Some(recettes(a, montrer))
    }

    /// Le mode Recette d'une cellule : les choses de la brique en colonnes, la
    /// racine en dernier ; toucher une ligne la choisit et ouvre sous elle ses
    /// champs et ses gestes.
    /// Déplie la liste des aspects de l'étape `etape` du verse `vi` ("" : la
    /// brique), ou la replie si elle l'était.
    fn deplier_aspect(&mut self, vi: usize, etape: String) {
        let k = (vi, etape);
        self.aspect_deplie = if self.aspect_deplie.as_ref() == Some(&k) { None } else { Some(k) };
    }

    /// Les briques que montrent seules les autres verses que `vi` (7.30), une fois
    /// chacune, hors de la brique qu'édite `vi` : leur nom, leur arbre (celui du
    /// catalogue, sinon la copie du verse) et leur id.
    pub(super) fn briques_des_verses(&self, vi: usize) -> Vec<(String, Arc<Arbre>, String)> {
        let editee = self.verses.get(vi).and_then(|v| v.edition.as_ref()).map(|e| e.brique.id.clone());
        let mut r: Vec<(String, Arc<Arbre>, String)> = Vec::new();
        for (k, v) in self.verses.iter().enumerate() {
            let Some(id) = v.brique() else { continue };
            if k == vi || Some(id) == editee.as_ref() || r.iter().any(|x| x.2 == *id) {
                continue;
            }
            let b = self.catalogue.as_ref().and_then(|c| c.briques.iter().find(|b| b.id == *id)).or_else(|| v.assemblage.briques.iter().find(|b| b.id == *id));
            if let Some((b, a)) = b.and_then(|b| b.csg.as_ref().map(|a| (b, a))) {
                r.push((b.nom.clone(), Arc::new(a.clone()), id.clone()));
            }
        }
        r
    }

    pub(super) fn contenu_recette(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let Some(vi) = self.cellules.get(&f).map(|c| c.verse) else { return };
        // Le rendu et les diagnostics de la brique, comme dans le catalogue : le
        // niveau 0 de la copie de travail ; les niveaux 1 à 3, ceux en cache de la
        // brique enregistrée, quand la copie ne s'en écarte pas
        let diagnostics = self.verses[vi].edition.as_ref().map(|e| {
            let m = self.modifiee(e);
            let br = if m { None } else { self.brique_par_id(&e.brique.id).cloned() }.unwrap_or_else(|| e.brique.clone());
            (br, self.rendus.get(&e.cle()).cloned(), m)
        });
        let diagnostics = diagnostics.map(|(br, rendu, m)| (self.lignes_diagnostics(&br, rendu, !m), m && br.csg.is_some()));
        let mut deplier = None;
        let mut b = cx.body(sub_id(RECETTE, f as usize), r, &self.scrolls);
        let (Some((choses, hors)), Some(e)) = (self.lire_recettes(vi), self.verses[vi].edition.as_ref()) else {
            cx.section(&mut b, "RECETTE");
            cx.note(&mut b, "La recette montre l'arbre CSG d'un verse d'une seule brique : choisis-en une dans le panneau Briques.");
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        let sel = self.choix_recette(vi).cloned();
        let menu = self.menu_recette.clone();
        let Some(a) = e.brique.csg.as_ref() else { return };
        cx.section(&mut b, "RECETTE");
        // Le nom de la brique, comme dans le Modeleur
        let mut nouvelle_brique: Option<Saisie> = None;
        // Un tag proposé, touché pour l'ajouter à la brique
        let mut tag_ajoute: Option<String> = None;
        let mut basculer_proposes = false;
        // Une famille proposée, touchée ; la liste repliée ou dépliée (7.40)
        let famille_choisie: Option<String>;
        let basculer_familles: bool;
        {
            let (dp, pale) = (cx.dp, cx.couleurs().pale);
            let h = (cx.commande() * 0.8).round();
            let xl = b.x + 70.0 * dp;
            let y = b.y + 2.0 * dp;
            cx.text_at(b.x, y + h / 2.0, "brique", 13.5, pale);
            let rc = Rect::new(xl, y, b.x + b.w - xl, h);
            let cle = sub_id(NOM_BRIQUE, f as usize);
            match self.saisie.as_mut().filter(|s| s.cle == cle) {
                Some(s) => clavier::champ_dans(cx, &b, rc, cle, "", &mut s.ed, &mut self.clavier, s.erreur, false),
                None => {
                    let mut ed = Edition::new(&e.brique.nom);
                    clavier::champ_dans(cx, &b, rc, cle, "", &mut ed, &mut self.clavier, false, false);
                    if self.clavier.cible == Some(cle) && self.saisie.as_ref().is_none_or(|s| s.cle != cle) {
                        nouvelle_brique = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::NomBrique, ed, erreur: false });
                    }
                }
            }
            b.y = y + h + 4.0 * dp;
            // Les tags (4.60.1), comme dans le Modeleur
            let y = b.y;
            cx.text_at(b.x, y + h / 2.0, "tags", 13.5, pale);
            let rc = Rect::new(xl, y, b.x + b.w - xl, h);
            let cle = sub_id(TAGS_BRIQUE, f as usize);
            match self.saisie.as_mut().filter(|s| s.cle == cle) {
                Some(s) => clavier::champ_dans(cx, &b, rc, cle, "aucun, séparés par des virgules", &mut s.ed, &mut self.clavier, s.erreur, false),
                None => {
                    let mut ed = Edition::new(&e.brique.tags.join(", "));
                    clavier::champ_dans(cx, &b, rc, cle, "aucun, séparés par des virgules", &mut ed, &mut self.clavier, false, false);
                    if self.clavier.cible == Some(cle) && self.saisie.as_ref().is_none_or(|s| s.cle != cle) {
                        nouvelle_brique = Some(Saisie { cle, verse: vi, etape: String::new(), champ: Champ::TagsBrique, ed, erreur: false });
                    }
                }
            }
            b.y = y + h + 4.0 * dp;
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
            // La famille (7.40), comme dans le Modeleur
            let fp = self.familles_proposees(&e.brique.famille);
            let (n, bascule, choisie) = champ_famille(cx, &mut b, &mut self.saisie, &mut self.clavier, f, vi, &e.brique.famille, &fp, self.familles_ouvertes);
            nouvelle_brique = nouvelle_brique.or(n);
            basculer_familles = bascule;
            famille_choisie = choisie;
            b.y += 2.0 * dp;
        }
        // Le diagramme de l'arbre, repliable
        let mut basculer_diagramme = false;
        if cx.note_depliable(&mut b, sub_id(DIAGRAMME, f as usize), self.diagramme_ouvert, "diagramme", "", false, &[]) {
            basculer_diagramme = true;
        }
        if self.diagramme_ouvert {
            diagramme(cx, &mut b, a);
        }
        let etat = if !self.modifiee(e) { "copie de travail, non modifiée".to_string() } else { format!("copie de travail, {} modifications", e.revision) };
        let mut note = format!("{} chose{} · {etat} ; la couronne marque la racine.", choses.len(), if choses.len() > 1 { "s" } else { "" });
        let libres = choses.iter().filter(|c| c.libre).count();
        if libres > 0 {
            note += &format!(" {libres} chose{} que rien n'utilise, en pointillés.", if libres > 1 { "s" } else { "" });
        }
        if hors > 0 {
            note += &format!(" {hors} étape{} hors de l'arbre (voir Étapes).", if hors > 1 { "s" } else { "" });
        }
        cx.note(&mut b, &note);
        let action = liens_copie(cx, &mut b, sub_id(ACTIONS_RECETTE, f as usize), e, self.abandon, self.modifiee(e));
        if let Some(((notes, lignes), modifiee)) = &diagnostics {
            for x in notes {
                cx.note(&mut b, x);
            }
            deplier = dessiner_diagnostics(cx, &mut b, sub_id(DEPLIER_DIAGNOSTIC, 100_000 + f as usize), lignes, &self.deplies);
            if *modifiee {
                cx.note(&mut b, "Niveaux de détail 1 à 3 : recalculés après l'enregistrement.");
            }
        }
        // L'aspect de toute la brique
        let aspects: Vec<(String, String, Color)> = self.catalogue.as_ref().map(|c| c.aspects.iter().map(|a| (a.id.clone(), a.nom.clone(), a.couleur)).collect()).unwrap_or_default();
        // Celui dont la liste est dépliée, dans ce verse : "" pour la brique
        let aspect_ouvert = self.aspect_deplie.as_ref().filter(|x| x.0 == vi).map(|x| x.1.clone());
        let mut aspect_brique = None;
        let mut deplier_aspect = None;
        if !aspects.is_empty() {
            match selecteur_aspect(cx, &mut b, sub_id(ACTIONS_RECETTE, 1000 + f as usize), &aspects, &e.brique.aspect, aspect_ouvert.as_deref() == Some(""), false) {
                Some(Some(x)) => aspect_brique = Some(x),
                Some(None) => deplier_aspect = Some(String::new()),
                None => {}
            }
        }
        if let Some(x) = &self.avis_modeleur {
            cx.note(&mut b, x);
        }
        let mut geste: Option<GesteRecette> = None;
        let bibliotheque: Vec<crate::procedure::Procedure> = self.catalogue.as_ref().map(|c| c.procedures.clone()).unwrap_or_default();
        let profils_bib = self.bibliotheque_profils();
        let reseaux_bib = self.bibliotheque_reseaux();
        let maillages_bib = self.bibliotheque_maillages();
        // Les briques des autres verses, seulement bloc d'ajout ouvert (7.30)
        let briques_v = if matches!(menu, Some(MenuRecette::Ajout(..))) { self.briques_des_verses(vi) } else { Vec::new() };
        let reperes: Vec<String> = self.metro.reperes.iter().map(|r| r.nom.clone()).collect();
        if menu == Some(MenuRecette::Nouvelle) {
            cx.note(&mut b, "La nouvelle chose commence par :");
            let n = structure::PRIMITIVES.len();
            let mut l: Vec<&str> = structure::PRIMITIVES.iter().map(|g| structure::libelle(g)).collect();
            l.push("Fermer");
            match cx.liens(&mut b, sub_id(NOUVELLE_CHOSE, f as usize * 2 + 1), &l) {
                Some(k) if k < n => geste = Some(GesteRecette::Nouvelle(Autre::Primitive(structure::PRIMITIVES[k].into()))),
                Some(_) => geste = Some(GesteRecette::Menu(None)),
                None => {}
            }
            if !bibliotheque.is_empty() {
                cx.note(&mut b, "ou par une procédure :");
                let l: Vec<&str> = bibliotheque.iter().map(|p| p.nom.as_str()).collect();
                if let Some(k) = cx.liens(&mut b, sub_id(NOUVELLE_CHOSE, 100_000 + f as usize), &l) {
                    geste = Some(GesteRecette::Nouvelle(Autre::Procedure(Arc::new(bibliotheque[k].clone()))));
                }
            }
            // Ou par un maillage de la bibliothèque, ouvert ou fermé (5.70)
            if !maillages_bib.is_empty() {
                cx.note(&mut b, &format!("ou par un maillage (origine {}) :", self.maille_origine.nom()));
                let l: Vec<&str> = maillages_bib.iter().map(|m| m.nom.as_str()).collect();
                if let Some(k) = cx.liens(&mut b, sub_id(NOUVELLE_CHOSE, 300_000 + f as usize), &l) {
                    geste = Some(GesteRecette::Nouvelle(Autre::Maillage(maillages_bib[k].clone(), self.maille_origine)));
                }
            }
            if !choses.is_empty() {
                cx.note(&mut b, "ou par une chose :");
                let l: Vec<String> = choses.iter().enumerate().map(|(n, c)| format!("{}.\u{a0}{}", n + 1, nom(&a.etapes[c.etape]))).collect();
                let l: Vec<&str> = l.iter().map(String::as_str).collect();
                if let Some(k) = cx.liens(&mut b, sub_id(NOUVELLE_CHOSE, 200_000 + f as usize), &l) {
                    geste = Some(GesteRecette::Nouvelle(Autre::Etape(a.etapes[choses[k].etape].id.clone())));
                }
            }
        } else if cx.liens(&mut b, sub_id(NOUVELLE_CHOSE, f as usize * 2), &["Nouvelle chose"]).is_some() {
            geste = Some(GesteRecette::Menu(Some(MenuRecette::Nouvelle)));
        }
        let menu = menu.filter(|m| *m != MenuRecette::Nouvelle);
        let (dp, col) = (cx.dp, cx.couleurs());
        let choisie = e.choisie.as_deref().and_then(|id| a.etapes.iter().position(|x| x.id == id));
        let surligne = [col.accent[0], col.accent[1], col.accent[2], 60];
        // Les colonnes : autant que la largeur en permet, de 240 dp au moins
        let ecart = 14.0 * dp;
        let ncol = (((b.w + ecart) / (240.0 * dp + ecart)).floor() as usize).clamp(1, choses.len().max(1));
        let lc = (b.w - ecart * (ncol as f32 - 1.0)) / ncol as f32;
        let (h_titre, h_ligne) = (40.0 * dp, 46.0 * dp);
        let mut nouvelle: Option<Saisie> = nouvelle_brique;
        // La ligne choisie et son atelier (haut, bas), à amener à l'écran après un geste
        let mut bloc: Option<(f32, f32)> = None;
        let mut y_rangee = b.y + 8.0 * dp;
        for (debut, rangee) in choses.chunks(ncol).enumerate().map(|(k, x)| (k * ncol, x)) {
            let mut bas = y_rangee;
            for (k, c) in rangee.iter().enumerate() {
                let n = debut + k;
                let x = b.x + k as f32 * (lc + ecart);
                let mut y = y_rangee;
                // Le titre, souligné d'orange ; la couronne pour la racine
                let titre = Rect::new(x, y, lc, h_titre);
                let et = &a.etapes[c.etape];
                let titre_choisi = match &sel {
                    Some(s) => s.partie == Partie::Titre && s.etape == et.id,
                    None => choisie == Some(c.etape),
                };
                if titre_choisi {
                    cx.dl.rrect(titre.inset(1.0 * dp), 6.0 * dp, surligne);
                }
                // La couronne de la racine, ou le cube en pointillés d'une chose
                // libre, devant le nom ; puis, pour toute chose autre que la racine,
                // l'export vers une brique neuve (7.00) : la brique de la barre du
                // bas, une flèche d'accent vers la droite sur sa gauche
                let marque = if c.racine { Some(Icon::Couronne) } else if c.libre { Some(Icon::ChoseLibre) } else { None };
                let dx = if marque.is_some() { 32.0 * dp } else { 0.0 };
                if let Some(i) = marque {
                    cx.icon(Rect::new(x + 2.0 * dp, y + 3.0 * dp, 28.0 * dp, 28.0 * dp), i, ORANGE);
                }
                let export = (!c.racine).then(|| Rect::new(x + 2.0 * dp + dx, y + 3.0 * dp, 28.0 * dp, 28.0 * dp));
                if let Some(ic) = export {
                    cx.icon(ic, Icon::Brique, col.texte);
                    cx.icon(Rect::new(ic.x - 3.0 * dp, ic.y + 9.0 * dp, 17.0 * dp, 17.0 * dp), Icon::FlecheDroite, col.accent);
                }
                let dx = if export.is_some() { dx + 32.0 * dp } else { dx };
                // Choisi par la Recette, le titre est le champ du nom (après sa marque) :
                // le reste de la ligne, à droite, la replie toujours au toucher
                let edition = titre_choisi && sel.is_some();
                // Le trait va aussi loin que ceux des lignes (jusqu'à leur icône) ;
                // le champ du nom prend la même largeur
                let w_titre = lc - 44.0 * dp;
                if !edition {
                    let t = cx.raccourcir(&nom(et), 17.0, w_titre - 6.0 * dp - dx);
                    cx.text_at(x + 6.0 * dp + dx, y + 17.0 * dp, &t, 17.0, col.texte);
                }
                cx.dl.line([x + 2.0 * dp, y + 34.0 * dp], [x + w_titre, y + 34.0 * dp], 3.0 * dp, ORANGE);
                if r.contains(titre.cx(), titre.y + titre.h / 2.0) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + 999), titre, Some(sub_id(RECETTE, f as usize))) {
                    let s = LigneChoisie { verse: vi, etape: et.id.clone(), partie: Partie::Titre };
                    geste = Some(GesteRecette::Choisir(if titre_choisi && sel.is_some() { None } else { Some(s) }));
                }
                if let Some(ic) = export {
                    if r.contains(ic.cx(), ic.y + ic.h / 2.0) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + 995), ic.inset(-3.0 * dp), Some(sub_id(RECETTE, f as usize))) {
                        geste = Some(GesteRecette::Exporter(et.id.clone()));
                    }
                }
                // Au bout du titre choisi, ses icônes (couleur du texte) : dupliquer la
                // chose ; prendre pour racine (la couronne, une flèche d'accent vers
                // elle), sauf pour la racine ; supprimer une chose libre
                let mut fin_champ = x + w_titre - 2.0 * dp;
                if edition {
                    let (s_ic, coul) = (21.0 * dp, cx.couleurs());
                    let cy = y + 18.0 * dp;
                    let mut icones = vec![(Icon::Copier, GesteRecette::Dupliquer, 998)];
                    if !c.racine {
                        icones.push((Icon::Couronne, GesteRecette::Racine, 997));
                    }
                    if c.libre && !c.racine {
                        icones.push((Icon::Corbeille, GesteRecette::Retirer { confirme: false }, 996));
                    }
                    for (k, (icone, g, cle)) in icones.into_iter().enumerate() {
                        let cxi = x + lc - 22.0 * dp - k as f32 * 31.0 * dp;
                        let ic = Rect::new(cxi - s_ic / 2.0, cy - s_ic / 2.0, s_ic, s_ic);
                        if icone == Icon::Couronne {
                            cx.icon(Rect::new(ic.x - 2.0 * dp, ic.y + 3.0 * dp, s_ic, s_ic), Icon::Couronne, coul.texte);
                            cx.icon(Rect::new(ic.x + s_ic * 0.5, ic.y - 3.0 * dp, s_ic * 0.6, s_ic * 0.6), Icon::FlecheVers, coul.accent);
                        } else {
                            cx.icon(ic, icone, coul.texte);
                        }
                        if cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + cle), ic.inset(-5.0 * dp), Some(sub_id(RECETTE, f as usize))) {
                            geste = Some(g);
                        }
                        fin_champ = fin_champ.min(ic.x - 8.0 * dp);
                    }
                }
                // Le champ, inscrit après la zone du titre : il la recouvre au toucher
                if edition {
                    let cle = sub_id(CHAMPS_RECETTE, (f as usize * 100 + 99) * 4);
                    let rc = Rect::new(x + 4.0 * dp + dx, y + 3.0 * dp, fin_champ - (x + 4.0 * dp + dx), 28.0 * dp);
                    match self.saisie.as_mut().filter(|s| s.cle == cle && s.etape == et.id) {
                        Some(s) => clavier::champ_dans(cx, &b, rc, cle, "", &mut s.ed, &mut self.clavier, s.erreur, false),
                        None => {
                            let mut ed = Edition::new(&et.nom);
                            clavier::champ_dans(cx, &b, rc, cle, "", &mut ed, &mut self.clavier, false, false);
                            if self.clavier.cible == Some(cle) && self.saisie.as_ref().is_none_or(|s| s.cle != cle || s.etape != et.id) {
                                nouvelle = Some(Saisie { cle, verse: vi, etape: et.id.clone(), champ: Champ::Nom, ed, erreur: false });
                            }
                        }
                    }
                }
                y += h_titre;
                if let (true, Some(s)) = (titre_choisi, &sel) {
                    let y0 = y - h_titre;
                    y = atelier(cx, &mut b, (x + 12.0 * dp, lc - 12.0 * dp, y), &mut self.saisie, &mut self.clavier, &mut nouvelle, &mut geste, menu.as_ref(), f, a, &choses, s, None, c.libre, &aspects, aspect_ouvert.as_deref(), &bibliotheque, &profils_bib, &reseaux_bib, &maillages_bib, &reperes);
                    bloc = Some((y0, y));
                }
                // Les lignes, puis le trait orange de la chose
                let y_trait = y;
                for (j, l) in c.lignes.iter().enumerate() {
                    let choix = l.choix(a, vi);
                    let designee = match &sel {
                        Some(s) => *s == choix,
                        None => choisie == Some(l.etape()),
                    };
                    // Insérer avant la ligne choisie : sa rangée d'ajout au-dessus d'elle
                    let y_avant = y;
                    if let (true, Some(s)) = (designee, &sel) {
                        y = rangee_ajout(cx, &mut b, (x + 12.0 * dp, lc - 12.0 * dp, y), Ou::Avant, f, menu.as_ref(), s, a, &choses, &bibliotheque, (&maillages_bib, self.maille_origine, &briques_v), &mut geste);
                    }
                    let rect = Rect::new(x + 12.0 * dp, y, lc - 12.0 * dp, h_ligne);
                    if designee {
                        cx.dl.rrect(rect.inset(1.0 * dp), 6.0 * dp, surligne);
                    }
                    let (libelle, valeurs) = textes(a, &choses, l);
                    let (icone, couleur, _) = signe_de(l);
                    let w_txt = rect.w - 44.0 * dp;
                    // Une ligne qui utilise une chose : un œil devant son titre, pour
                    // aller à la chose
                    let oeil = match l {
                        Ligne::Chose { chose, .. } => Some(Rect::new(rect.x + 2.0 * dp, y + 4.0 * dp, 18.0 * dp, 18.0 * dp)).zip(Some(a.etapes[choses[*chose].etape].id.clone())),
                        _ => None,
                    };
                    let dx_t = if oeil.is_some() { 24.0 * dp } else { 0.0 };
                    if let Some((ic, _)) = &oeil {
                        cx.icon(*ic, Icon::Oeil, col.texte);
                    }
                    let t = cx.raccourcir(&libelle, 15.0, w_txt - dx_t);
                    cx.text_at(rect.x + 4.0 * dp + dx_t, y + 13.0 * dp, &t, 15.0, col.texte);
                    // La pastille (rectangle franc, comme un coup de surligneur), puis les valeurs
                    let mut xv = rect.x + 4.0 * dp;
                    if let Some((p, fond)) = pastille(a, l) {
                        let p = cx.raccourcir(&p, 11.5, w_txt / 2.0);
                        let wp = cx.mesure(&p, 11.5) + 8.0 * dp;
                        cx.dl.rrect(Rect::new(xv, y + 22.0 * dp, wp, 16.0 * dp), 0.0, fond);
                        cx.text_at(xv + 4.0 * dp, y + 30.0 * dp, &p, 11.5, ENCRE);
                        xv += wp + 6.0 * dp;
                    }
                    let t = cx.raccourcir(&valeurs, 11.5, (rect.x + w_txt - xv).max(0.0));
                    cx.text_at(xv, y + 30.0 * dp, &t, 11.5, col.pale);
                    cx.dl.line([rect.x + 2.0 * dp, y + 40.0 * dp], [rect.x + w_txt, y + 40.0 * dp], 2.5 * dp, couleur);
                    cx.icon(Rect::new(rect.right() - 34.0 * dp, y + 8.0 * dp, 28.0 * dp, 28.0 * dp), icone, couleur);
                    if r.contains(rect.cx(), rect.y + rect.h / 2.0) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + j), rect, Some(sub_id(RECETTE, f as usize))) {
                        geste = Some(GesteRecette::Choisir(if designee && sel.is_some() { None } else { Some(choix) }));
                    }
                    if let Some((ic, id)) = oeil {
                        if r.contains(ic.cx(), ic.cy()) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + 500 + j), ic.inset(-6.0 * dp), Some(sub_id(RECETTE, f as usize))) {
                            geste = Some(GesteRecette::Voir(id));
                        }
                    }
                    y += h_ligne;
                    if let (true, Some(s)) = (designee, &sel) {
                        let y0 = y_avant;
                        y = atelier(cx, &mut b, (x + 12.0 * dp, lc - 12.0 * dp, y), &mut self.saisie, &mut self.clavier, &mut nouvelle, &mut geste, menu.as_ref(), f, a, &choses, s, Some(l), false, &aspects, aspect_ouvert.as_deref(), &bibliotheque, &profils_bib, &reseaux_bib, &maillages_bib, &reperes);
                        // Après l'étape choisie et son atelier : insérer après elle
                        y = rangee_ajout(cx, &mut b, (x + 12.0 * dp, lc - 12.0 * dp, y), Ou::Apres, f, menu.as_ref(), s, a, &choses, &bibliotheque, (&maillages_bib, self.maille_origine, &briques_v), &mut geste);
                        bloc = Some((y0, y));
                    }
                }
                // La chose choisie par son titre : « Ajouter » après sa dernière étape
                if let (true, Some(s)) = (titre_choisi, &sel) {
                    let y0 = y;
                    y = rangee_ajout(cx, &mut b, (x + 12.0 * dp, lc - 12.0 * dp, y), Ou::Fin, f, menu.as_ref(), s, a, &choses, &bibliotheque, (&maillages_bib, self.maille_origine, &briques_v), &mut geste);
                    if matches!(menu, Some(MenuRecette::Ajout(Ou::Fin, _))) {
                        bloc = Some((y0, y));
                    }
                }
                if y > y_trait {
                    cx.dl.line([x + 5.0 * dp, y_trait], [x + 5.0 * dp, y - 4.0 * dp], 3.0 * dp, ORANGE);
                }
                bas = bas.max(y + 10.0 * dp);
            }
            y_rangee = bas + ecart;
        }
        b.y = y_rangee;
        let (id_corps, vue) = (b.id(), b.rect());
        cx.body_end(b, &mut self.scrolls);
        // Après un geste : la ligne choisie et son atelier à l'écran (le haut d'abord
        // s'ils n'y tiennent pas)
        if std::mem::take(&mut self.amener_recette) {
            if let Some((y0, y1)) = bloc {
                let decale = if y1 > vue.bottom() { (y1 - vue.bottom()).min(y0 - vue.y) } else if y0 < vue.y { y0 - vue.y } else { 0.0 };
                if let Some(x) = self.scrolls.get_mut(&id_corps).filter(|_| decale != 0.0) {
                    x.0 += decale;
                    // Cette image est dessinée : la suivante montre la vue décalée,
                    // sans attendre un toucher
                    self.image_de_plus = true;
                }
            }
        }
        if basculer_diagramme {
            self.diagramme_ouvert = !self.diagramme_ouvert;
        }
        if let Some(k) = deplier {
            if !self.deplies.remove(&k) {
                self.deplies.insert(k);
            }
        }
        if let Some(a) = action {
            self.action_copie(vi, a);
        }
        if let Some(x) = deplier_aspect {
            self.active = f;
            self.deplier_aspect(vi, x);
        }
        if let Some(x) = aspect_brique {
            self.active = f;
            self.aspect_deplie = None;
            if let Err(x) = self.changer_aspect(vi, None, &x) {
                self.avis_modeleur = Some(x);
            }
        }
        if let Some(g) = geste {
            self.active = f;
            if let Err(x) = self.geste_recette(vi, g) {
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
        // Un autre champ prend le focus : le précédent est validé d'abord
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_modeleur = None;
            self.saisie = Some(n);
        }
    }

    /// Applique un geste du mode Recette au verse `vi`.
    pub(super) fn geste_recette(&mut self, vi: usize, g: GesteRecette) -> Result<(), String> {
        // Le champ en cours d'abord : le nom d'une chose peut changer son étape
        // (voir structure::nommer_chose), et donc la ligne choisie
        let _ = self.valider_saisie();
        let sel = self.choix_recette(vi).cloned();
        let titre = || match &sel {
            Some(s) if s.partie == Partie::Titre => Ok(s.etape.clone()),
            _ => Err("choisis d'abord le titre d'une chose".to_string()),
        };
        let choisir = |etape: String, partie: Partie| Some(LigneChoisie { verse: vi, etape, partie });
        if !matches!(g, GesteRecette::Choisir(_)) {
            self.amener_recette = true;
        }
        match g {
            GesteRecette::Choisir(mut s) => {
                // Une transformation ajoutée puis laissée neutre : son union d'un
                // seul opérande, s'il en fallait une, n'a plus de raison d'être
                if let Some(LigneChoisie { etape, partie: Partie::Transformation(t), .. }) = &sel {
                    let a = self.verses[vi].edition.as_ref().and_then(|e| e.brique.csg.as_ref());
                    let reste = a.and_then(|a| a.etape(etape).filter(|e| structure::enveloppe_vide(a, e))).map(|e| e.renvois[0].1.clone());
                    if let Some(reste) = reste {
                        let (etape, t) = (etape.clone(), *t);
                        self.structurer(vi, |a, _| structure::neutraliser(a, &etape, t).map(|_| None))?;
                        if let Some(s) = s.as_mut().filter(|s| s.etape == etape) {
                            s.etape = reste;
                        }
                    }
                }
                self.menu_recette = None;
                self.structure = None;
                let e = self.verses.get_mut(vi).and_then(|v| v.edition.as_mut()).ok_or("plus de copie de travail")?;
                e.choisie = s.as_ref().map(|s| s.etape.clone());
                self.ligne_recette = s;
            }
            GesteRecette::Menu(m) => self.menu_recette = m,
            GesteRecette::Signe(sg) => {
                let Some(LigneChoisie { etape, partie: Partie::Operande(Some(p)), .. }) = &sel else {
                    return Err("seule une ligne ajoutée à une chose change de signe (pas son départ)".into());
                };
                let (etape, p) = (etape.clone(), p.clone());
                self.structurer(vi, |a, _| structure::changer_operation(a, &p, sg.genre()).map(|_| Some(etape)))?;
            }
            GesteRecette::Ajouter(sg, autre) => {
                let id = titre()?;
                let mut fait = None;
                self.structurer(vi, |a, gr| {
                    let (op, c) = structure::ajouter_en_fin(a, &id, sg.genre(), Some(autre), gr)?;
                    fait = Some((op, c.clone()));
                    Ok(Some(c))
                })?;
                self.menu_recette = None;
                if let Some((op, c)) = fait {
                    self.ligne_recette = choisir(c, Partie::Operande(Some(op)));
                }
            }
            GesteRecette::Inserer(apres, quoi) => {
                use structure::Pas;
                let s = sel.ok_or("aucune ligne choisie")?;
                let genre = match &quoi {
                    Quoi::Transformation(g) => Some(*g),
                    _ => None,
                };
                let mut neuve = None;
                self.structurer(vi, |a, gr| {
                    let montrer = match &s.partie {
                        Partie::Transformation(g) => a.etapes.iter().position(|x| x.id == s.etape).map(|i| (i, *g)),
                        _ => None,
                    };
                    let (choses, _) = recettes(a, montrer);
                    let (c, j) = choses.iter().find_map(|c| c.lignes.iter().position(|l| l.choix(a, vi) == s).map(|j| (c, j))).ok_or("ligne introuvable")?;
                    // La place de la ligne neuve ; rien ne s'insère avant le départ
                    let p = if apres { j + 1 } else { j };
                    if p == 0 {
                        return Err("rien ne s'insère avant le départ d'une chose : ajoute après lui".into());
                    }
                    let haut = a.etapes[c.etape].id.clone();
                    let mut pas = pas_de(a, c)?;
                    let (haut, pas, choix) = match quoi {
                        Quoi::Transformation(g) => {
                            pas.insert(p, Pas::Transformation(g, if g == 2 { [1.0; 3] } else { [0.0; 3] }));
                            (haut, pas, None)
                        }
                        q => {
                            // Ajoutée à la fin, puis mise à sa place
                            let (op, choix) = match q {
                                Quoi::Operation(sg, x) => {
                                    let (op, b) = structure::ajouter_en_fin(a, &haut, sg.genre(), Some(x), gr)?;
                                    let ch = LigneChoisie { verse: vi, etape: b, partie: Partie::Operande(Some(op.clone())) };
                                    (op, ch)
                                }
                                _ => {
                                    let (op, _) = structure::ajouter_en_fin(a, &haut, "repeat", None, gr)?;
                                    let ch = LigneChoisie { verse: vi, etape: op.clone(), partie: Partie::Repetition };
                                    (op, ch)
                                }
                            };
                            let (choses, _) = recettes(a, None);
                            let c = choses.iter().find(|c| a.etapes[c.etape].id == op).ok_or("la chose agrandie est introuvable")?;
                            let mut pas = pas_de(a, c)?;
                            let d = pas.pop().ok_or("une chose vide")?;
                            pas.insert(p.min(pas.len()), d);
                            (op, pas, Some(choix))
                        }
                    };
                    let h = structure::reecrire_chose(a, &haut, &pas, gr)?;
                    // Une transformation neuve est neutre : la trouver à sa place,
                    // montrée
                    neuve = choix.or_else(|| {
                        let g = genre?;
                        (0..a.etapes.len()).find_map(|i| {
                            let (choses, _) = recettes(a, Some((i, g)));
                            let c = choses.iter().find(|c| a.etapes[c.etape].id == h)?;
                            match c.lignes.get(p) {
                                Some(l @ Ligne::Transformation { genre, etape, .. }) if *genre == g && *etape == i => Some(l.choix(a, vi)),
                                _ => None,
                            }
                        })
                    });
                    Ok(neuve.as_ref().map(|n| n.etape.clone()).or(Some(h)))
                })?;
                self.menu_recette = None;
                self.ligne_recette = neuve;
            }
            GesteRecette::Transformer(t) => {
                let id = titre()?;
                let mut porte = None;
                self.structurer(vi, |a, gr| {
                    let p = structure::preparer_transformation(a, &id, t, gr)?;
                    porte = Some(p.clone());
                    Ok(Some(p))
                })?;
                self.menu_recette = None;
                if let Some(p) = porte {
                    self.ligne_recette = choisir(p, Partie::Transformation(t));
                }
            }
            GesteRecette::Repeter => {
                let id = titre()?;
                let mut fait = None;
                self.structurer(vi, |a, gr| {
                    let (op, _) = structure::ajouter_en_fin(a, &id, "repeat", None, gr)?;
                    fait = Some(op.clone());
                    Ok(Some(op))
                })?;
                self.menu_recette = None;
                if let Some(op) = fait {
                    self.ligne_recette = choisir(op, Partie::Repetition);
                }
            }
            GesteRecette::Retirer { confirme } => {
                let s = sel.ok_or("aucune ligne choisie")?;
                if !confirme {
                    // Les choses qui partiraient ; l'opération repliée n'en est pas
                    // une : sa chose continue, sous ce qui reste
                    let a = self.verses[vi].edition.as_ref().and_then(|e| e.brique.csg.as_ref()).ok_or("pas d'arbre CSG")?;
                    let mut apres = a.clone();
                    retrait(&mut apres, &s)?;
                    let replie = match &s.partie {
                        Partie::Operande(Some(p)) => Some(p.as_str()),
                        Partie::Repetition => Some(s.etape.as_str()),
                        _ => None,
                    };
                    let partis: Vec<String> = recettes(a, None).0.iter().map(|c| &a.etapes[c.etape]).filter(|e| apres.etape(&e.id).is_none() && replie != Some(e.id.as_str())).map(nom).collect();
                    if !partis.is_empty() {
                        self.menu_recette = Some(MenuRecette::Retirer(partis));
                        return Ok(());
                    }
                }
                // Une chose détachée reste, libre : son titre est choisi
                let mut libre = None;
                self.structurer(vi, |a, _| {
                    let d = detache(a, &s);
                    retrait(a, &s)?;
                    libre = d.then(|| s.etape.clone());
                    Ok(libre.clone())
                })?;
                self.menu_recette = None;
                self.ligne_recette = libre.and_then(|id| choisir(id, Partie::Titre));
            }
            GesteRecette::ValeurProcedure(etape, nom, v) => self.valeur_etape(vi, &etape, &nom, &v)?,
            GesteRecette::Unite(etape, u) => self.modifier(vi, &etape, &Champ::Nombre("unite".into()), &format!("{u}"))?,
            GesteRecette::Repere(etape, k, orienter) => self.appliquer_repere(vi, &etape, k, orienter)?,
            GesteRecette::MajProfil(etape, id) => {
                let p = self.bibliotheque_profils().into_iter().find(|q| q.id == id).ok_or(format!("profil {id} absent de la bibliothèque"))?;
                self.structurer(vi, |a, _| {
                    for q in a.profils.iter_mut().filter(|q| q.id == id) {
                        *q = p.clone();
                    }
                    Ok(Some(etape.clone()))
                })?;
            }
            GesteRecette::MajReseau(etape, id) => {
                let r = self.bibliotheque_reseaux().into_iter().find(|q| q.id == id).ok_or(format!("réseau {id} absent de la bibliothèque"))?;
                self.structurer(vi, |a, _| {
                    for q in a.reseaux.iter_mut().filter(|q| q.id == id) {
                        *q = r.clone();
                    }
                    Ok(Some(etape.clone()))
                })?;
            }
            GesteRecette::MajMaillage(etape, id) => {
                // Le placement de l'étape (son « déplacer ») reste celui choisi
                let m = self.bibliotheque_maillages().into_iter().find(|q| q.id == id).ok_or(format!("maillage {id} absent de la bibliothèque"))?;
                let neuf = Arc::new(m.vers_brique()?);
                self.structurer(vi, |a, _| {
                    for q in a.maillages.iter_mut().filter(|q| q.id == id) {
                        *q = neuf.clone();
                    }
                    Ok(Some(etape.clone()))
                })?;
            }
            GesteRecette::MettreAJour(etape) => {
                let a = self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.brique.csg.as_ref()).ok_or("pas d'arbre CSG")?;
                let id = a.etape(&etape).map(|e| e.procedure.clone()).ok_or("étape introuvable")?;
                let p = Arc::new(self.procedure(&id).cloned().ok_or(format!("procédure {id} absente de la bibliothèque"))?);
                self.structurer(vi, |a, _| structure::mettre_a_jour_procedure(a, &p).map(|_| Some(etape.clone())))?;
            }
            GesteRecette::Nouvelle(debut) => {
                let mut neuve = None;
                self.structurer(vi, |a, gr| {
                    let id = structure::nouvelle_chose(a, &debut, gr)?;
                    neuve = Some(id.clone());
                    Ok(Some(id))
                })?;
                self.menu_recette = None;
                if let Some(id) = neuve {
                    self.ligne_recette = choisir(id, Partie::Titre);
                }
            }
            GesteRecette::Deplacer(monter) => {
                let s = sel.ok_or("aucune ligne choisie")?;
                let mut neuve = None;
                self.structurer(vi, |a, gr| {
                    let montrer = match &s.partie {
                        Partie::Transformation(g) => a.etapes.iter().position(|x| x.id == s.etape).map(|i| (i, *g)),
                        _ => None,
                    };
                    let (haut, pas, k) = deplacement(a, &recettes(a, montrer).0, &s, monter)?;
                    let h = structure::reecrire_chose(a, &haut, &pas, gr)?;
                    // La ligne déplacée reste choisie, à sa nouvelle place
                    let (choses, _) = recettes(a, None);
                    neuve = choses.iter().find(|c| a.etapes[c.etape].id == h).and_then(|c| c.lignes.get(k)).map(|l| l.choix(a, vi));
                    Ok(neuve.as_ref().map(|n| n.etape.clone()))
                })?;
                self.menu_recette = None;
                self.ligne_recette = neuve;
            }
            GesteRecette::Dissoudre => {
                let s = sel.ok_or("aucune ligne choisie")?;
                let mut haut = None;
                self.structurer(vi, |a, _| {
                    // La chose qui l'emploie : choisie ensuite par son titre
                    let (choses, _) = recettes(a, None);
                    haut = choses.iter().find(|c| c.lignes.iter().any(|l| l.choix(a, vi) == s)).map(|c| a.etapes[c.etape].id.clone());
                    structure::dissoudre(a, &s.etape)?;
                    Ok(haut.clone())
                })?;
                self.menu_recette = None;
                self.ligne_recette = haut.and_then(|h| choisir(h, Partie::Titre));
            }
            GesteRecette::Envelopper => {
                let s = sel.ok_or("aucune ligne choisie")?;
                if !matches!(s.partie, Partie::Operande(_)) {
                    return Err("choisis d'abord la ligne d'une primitive ou d'une procédure".into());
                }
                let mut chose = None;
                self.structurer(vi, |a, gr| {
                    let w = structure::envelopper(a, &s.etape, gr)?;
                    chose = Some(w.clone());
                    Ok(Some(w))
                })?;
                self.menu_recette = None;
                // La chose neuve est choisie par son titre : la renommer, lui
                // ajouter des lignes
                self.ligne_recette = chose.and_then(|c| choisir(c, Partie::Titre));
            }
            GesteRecette::Racine => {
                let id = titre()?;
                self.structurer(vi, |a, _| structure::prendre_racine(a, &id).map(|_| Some(id.clone())))?;
                self.menu_recette = None;
            }
            GesteRecette::Aspect(etape, aspect) => {
                self.aspect_deplie = None;
                self.changer_aspect(vi, etape.as_deref(), &aspect)?;
            }
            GesteRecette::DeplierAspect(etape) => self.deplier_aspect(vi, etape.unwrap_or_default()),
            GesteRecette::Dupliquer => {
                let id = titre()?;
                let mut copie = None;
                self.structurer(vi, |a, gr| {
                    let choses: std::collections::HashSet<String> = recettes(a, None).0.iter().map(|c| a.etapes[c.etape].id.clone()).collect();
                    let c = structure::copier_chose(a, &id, &choses, gr)?;
                    copie = Some(c.clone());
                    Ok(Some(c))
                })?;
                self.menu_recette = None;
                // La copie, libre, est choisie : elle se montre en tête
                if let Some(c) = copie {
                    self.ligne_recette = choisir(c, Partie::Titre);
                }
            }
            GesteRecette::Exporter(id) => {
                self.menu_recette = None;
                let msg = self.exporter_chose(vi, &id)?;
                self.avis_modeleur = Some(msg);
            }
            GesteRecette::VoirChose => {
                let s = sel.ok_or("aucune ligne choisie")?;
                return self.geste_recette(vi, GesteRecette::Choisir(choisir(s.etape, Partie::Titre)));
            }
            GesteRecette::Voir(id) => {
                self.menu_recette = None;
                return self.geste_recette(vi, GesteRecette::Choisir(choisir(id, Partie::Titre)));
            }
        }
        Ok(())
    }

    /// Pour le pilote : recette [aucune | ligne <chose> <ligne, 0 : le titre> |
    /// signe <+|-|&> | ajouter <+|-|&> <primitive | chose n> | ajouter
    /// <deplacer|tourner|echelle|repeter> | retirer | voir | racine |
    /// nouvelle <primitive | procedure id | maillage id|nom | chose n> | dissoudre].
    /// Retirer le titre d'une chose libre la supprime. Les valeurs se
    /// règlent avec la commande valeur.
    pub(super) fn piloter_recette(&mut self, m: &[String]) -> Result<String, String> {
        let Some(quoi) = m.get(1) else { return self.decrire_recette() };
        let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
        if quoi == "morceaux" {
            // Les morceaux de la jonction de la ligne choisie, sans rien changer
            let p = match self.choix_recette(vi).map(|s| &s.partie) {
                Some(Partie::Operande(Some(p))) => p.clone(),
                _ => return Err("choisir d'abord une ligne ajoutée (recette ligne c j)".into()),
            };
            let a = self.verses[vi].edition.as_ref().and_then(|e| e.brique.csg.as_ref()).ok_or("pas d'arbre CSG")?;
            let op = a.etape(&p).filter(|o| o.genre == "union").ok_or("la ligne n'est pas ajoutée par une union")?;
            let d = op.nombre("chanfrein").filter(|&d| d > 0.0).ok_or("pas de chanfrein sur cette jonction")?;
            let segs = op.nombre("segs_chanfrein").unwrap_or(1.0).round().max(1.0) as usize;
            let renvoi = |k: &str| op.renvois.iter().find(|(c, _)| c == k).map(|(_, r)| r.clone()).ok_or(format!("pas d'opérande {k}"));
            let (ia, ib) = (renvoi("a")?, renvoi("b")?);
            let ev = crate::csg::evaluer(a);
            let volume = |id: &str| ev.etapes.iter().find(|x| x.0 == id).map(|x| x.3.clone()).ok_or(format!("{id} non calculée"));
            let (va, vb) = (volume(&ia)?, volume(&ib)?);
            return Ok(crate::chanfrein::decrire(&va, &vb, d, segs)?.join("\n"));
        }
        if quoi == "maj" {
            return self.piloter_maj(vi, m.get(2).map(String::as_str), m.get(3).map(String::as_str));
        }
        if quoi == "jonction" {
            // Le chanfrein de la jonction de la ligne choisie : d [segs]
            let p = match self.choix_recette(vi).map(|s| &s.partie) {
                Some(Partie::Operande(Some(p))) => p.clone(),
                _ => return Err("choisir d'abord une ligne ajoutée (recette ligne c j)".into()),
            };
            let d = m.get(2).ok_or("recette jonction <chanfrein> [segs]")?.clone();
            self.modifier(vi, &p, &Champ::Nombre("chanfrein".into()), &d)?;
            if let Some(n) = m.get(3) {
                self.modifier(vi, &p, &Champ::Nombre("segs_chanfrein".into()), n)?;
            }
            return self.decrire_recette();
        }
        let (choses, _) = self.lire_recettes(vi).ok_or("pas de copie de travail avec un arbre CSG dans le verse de la cellule active")?;
        let a = self.verses[vi].edition.as_ref().and_then(|e| e.brique.csg.as_ref()).ok_or("pas d'arbre CSG")?;
        let arg = |k: usize| m.get(k).map(String::as_str).ok_or_else(|| format!("argument {k} manquant"));
        let numero = |k: usize| -> Result<usize, String> { arg(k)?.parse::<usize>().map_err(|_| format!("« {} » : un numéro", m[k])) };
        let chose = |n: usize| choses.get(n.wrapping_sub(1)).ok_or(format!("pas de chose {n}"));
        // Une brique seule d'un autre verse (7.30), par son numéro dans la liste du
        // bloc d'ajout, son id ou son nom (les mots à partir de k)
        let brique_v = |k: usize| -> Result<Autre, String> {
            let n = m.get(k..).map(|x| x.join(" ")).unwrap_or_default();
            let l = self.briques_des_verses(vi);
            let i = n.parse::<usize>().ok().filter(|i| (1..=l.len()).contains(i)).map(|i| i - 1).or_else(|| l.iter().position(|x| x.0 == n || x.2 == n));
            let x = i.and_then(|i| l.into_iter().nth(i)).ok_or(format!("pas de brique « {n} » seule dans un autre verse"))?;
            Ok(Autre::Brique(x.0, x.1))
        };
        // Un maillage de la bibliothèque, par son id ou son nom (les mots à partir de k)
        let maille = |k: usize| -> Result<Autre, String> {
            let n = m.get(k..).map(|x| x.join(" ")).unwrap_or_default();
            let x = self.bibliotheque_maillages().into_iter().find(|x| x.id == n || x.nom == n).ok_or(format!("pas de maillage « {n} » dans la bibliothèque"))?;
            Ok(Autre::Maillage(x, self.maille_origine))
        };
        // Ce qu'ajoute « ajouter » ou « inserer », lu à partir de l'argument d
        let lire_quoi = |d: usize| -> Result<Quoi, String> {
            Ok(match arg(d)? {
                "deplacer" => Quoi::Transformation(0),
                "tourner" => Quoi::Transformation(1),
                "echelle" => Quoi::Transformation(2),
                "repeter" => Quoi::Repetition,
                s => {
                    let sg = Signe::lire(s)?;
                    match arg(d + 1)? {
                        "chose" => Quoi::Operation(sg, Autre::Etape(a.etapes[chose(numero(d + 2)?)?.etape].id.clone())),
                        p if structure::PRIMITIVES.contains(&p) => Quoi::Operation(sg, Autre::Primitive(p.into())),
                        "procedure" => Quoi::Operation(sg, Autre::Procedure(Arc::new(self.procedure(arg(d + 2)?).cloned().ok_or(format!("pas de procédure {} dans la bibliothèque", arg(d + 2)?))?))),
                        "maillage" => Quoi::Operation(sg, maille(d + 2)?),
                        "brique" => Quoi::Operation(sg, brique_v(d + 2)?),
                        p => return Err(format!("« {p} » : une primitive ({}), procedure <id>, maillage <id|nom>, brique <n|id|nom> ou chose <n>", structure::PRIMITIVES.join(", "))),
                    }
                }
            })
        };
        let g = match quoi.as_str() {
            "aucune" => GesteRecette::Choisir(None),
            "ligne" => {
                let c = chose(numero(2)?)?;
                let j = numero(3)?;
                GesteRecette::Choisir(Some(match j {
                    0 => LigneChoisie { verse: vi, etape: a.etapes[c.etape].id.clone(), partie: Partie::Titre },
                    j => c.lignes.get(j - 1).ok_or(format!("pas de ligne {j}"))?.choix(a, vi),
                }))
            }
            "signe" => GesteRecette::Signe(Signe::lire(arg(2)?)?),
            "ajouter" => match lire_quoi(2)? {
                Quoi::Operation(sg, x) => GesteRecette::Ajouter(sg, x),
                Quoi::Transformation(t) => GesteRecette::Transformer(t),
                Quoi::Repetition => GesteRecette::Repeter,
            },
            "inserer" => match arg(2)? {
                "avant" => GesteRecette::Inserer(false, lire_quoi(3)?),
                "apres" => GesteRecette::Inserer(true, lire_quoi(3)?),
                x => return Err(format!("« {x} » : avant ou apres")),
            },
            "retirer" => GesteRecette::Retirer { confirme: true },
            "nouvelle" => match arg(2)? {
                p if structure::PRIMITIVES.contains(&p) => GesteRecette::Nouvelle(Autre::Primitive(p.into())),
                "procedure" => GesteRecette::Nouvelle(Autre::Procedure(Arc::new(self.procedure(arg(3)?).cloned().ok_or(format!("pas de procédure {} dans la bibliothèque", arg(3)?))?))),
                "chose" => GesteRecette::Nouvelle(Autre::Etape(a.etapes[chose(numero(3)?)?.etape].id.clone())),
                "maillage" => GesteRecette::Nouvelle(maille(3)?),
                p => return Err(format!("« {p} » : une primitive ({}), procedure <id>, maillage <id|nom> ou chose <n>", structure::PRIMITIVES.join(", "))),
            },
            "voir" => GesteRecette::VoirChose,
            "racine" => GesteRecette::Racine,
            "dissoudre" => GesteRecette::Dissoudre,
            "envelopper" => GesteRecette::Envelopper,
            "dupliquer" => GesteRecette::Dupliquer,
            "exporter" => GesteRecette::Exporter(match m.get(2) {
                Some(_) => a.etapes[chose(numero(2)?)?.etape].id.clone(),
                None => self.choix_recette(vi).filter(|s| s.partie == Partie::Titre).map(|s| s.etape.clone()).ok_or("recette exporter <n>, ou choisis d'abord le titre d'une chose")?,
            }),
            "monter" => GesteRecette::Deplacer(true),
            "descendre" => GesteRecette::Deplacer(false),
            x => return Err(format!("recette {x} : recette [aucune | ligne c j | signe s | ajouter s primitive | ajouter s procedure id | ajouter s maillage id|nom | ajouter s brique n|id|nom | ajouter s chose n | ajouter deplacer|tourner|echelle|repeter | inserer avant|apres <comme ajouter> | retirer | envelopper | dissoudre | voir | racine | dupliquer | exporter [n] | monter | descendre | nouvelle primitive | nouvelle procedure id | nouvelle maillage id|nom | jonction d [segs] | morceaux | maj [tout | procedure|profil|reseau|maillage <id>]]")),
        };
        self.geste_recette(vi, g)?;
        self.decrire_recette()
    }

    /// Exporte la chose `id` du verse `vi`, pas la racine, vers une brique neuve
    /// du catalogue (7.00) : la chose pour racine, ses sous-étapes et les copies
    /// dont elles se servent ; le nom de la chose, la couleur et l'aspect de la
    /// brique ; aucun slot. La copie de travail reste ouverte.
    fn exporter_chose(&mut self, vi: usize, id: &str) -> Result<String, String> {
        if !self.valider_saisie() {
            return Err("valeur refusée dans le champ en cours".into());
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail")?;
        let a = e.brique.csg.as_ref().ok_or("pas d'arbre CSG")?;
        if a.racine == id {
            return Err("la racine ne s'exporte pas : c'est toute la brique".into());
        }
        let arbre = structure::extraire_chose(a, id)?;
        let nom = a.etape(id).map(nom).unwrap_or_else(|| id.to_string());
        let ms = maintenant_ms();
        let br = Brique {
            id: format!("br-{}", base36(ms)),
            nom,
            tags: Vec::new(),
            // Une chose exportée reste dans la famille de sa brique (7.40)
            famille: e.brique.famille.clone(),
            couleur: e.brique.couleur,
            forme: String::new(),
            slots: Vec::new(),
            csg: Some(arbre),
            modifiee: stock::date_iso(ms),
            origine: String::new(),
            aspect: e.brique.aspect.clone(),
        };
        Stock::new(dossier).enregistrer_brique(&br)?;
        self.relire();
        Ok(format!("Exportée : « {} » ({}) est dans le catalogue, sans slot.", br.nom, br.id))
    }

    /// Les copies que la brique du verse `vi` garde (2.10.1) : (genre, id, nom,
    /// état face à la bibliothèque : à jour, changée, absente ; pour une
    /// procédure, une étape qui l'exécute).
    fn copies_brique(&self, vi: usize) -> Result<Vec<(&'static str, String, String, Option<bool>, String)>, String> {
        let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).ok_or("pas de copie de travail dans le verse de la cellule active")?;
        let a = e.brique.csg.as_ref().ok_or("pas d'arbre CSG")?;
        let (bp, br) = (self.bibliotheque_profils(), self.bibliotheque_reseaux());
        let mut l = Vec::new();
        for p in &a.procedures {
            let etape = a.etapes.iter().find(|x| x.procedure == p.id).map(|x| x.id.clone()).unwrap_or_default();
            l.push(("procedure", p.id.clone(), p.nom.clone(), self.procedure(&p.id).map(|q| crate::procedure::meme_texte(&q.texte, &p.texte)), etape));
        }
        for p in &a.profils {
            l.push(("profil", p.id.clone(), p.nom.clone(), bp.iter().find(|q| q.id == p.id).map(|q| q.as_ref() == p.as_ref()), String::new()));
        }
        for r in &a.reseaux {
            l.push(("reseau", r.id.clone(), r.nom.clone(), br.iter().find(|q| q.id == r.id).map(|q| q.as_ref() == r.as_ref()), String::new()));
        }
        // Les maillages que des étapes montrent (6.10)
        let bm = self.bibliotheque_maillages();
        for m in a.maillages.iter().filter(|m| a.etapes.iter().any(|e| e.maillage == m.id)) {
            let etape = a.etapes.iter().find(|x| x.maillage == m.id).map(|x| x.id.clone()).unwrap_or_default();
            l.push(("maillage", m.id.clone(), m.source.clone(), bm.iter().find(|q| q.id == m.id).map(|q| q.meme_que(m)), etape));
        }
        Ok(l)
    }

    /// recette maj [tout | procedure|profil|reseau|maillage <id>] : sans argument, les
    /// copies de la brique et leur état ; sinon les copies changées dans la
    /// bibliothèque en reprennent la version (le « Mettre à jour » de la Recette).
    fn piloter_maj(&mut self, vi: usize, genre: Option<&str>, id: Option<&str>) -> Result<String, String> {
        let usage = "recette maj [tout | procedure|profil|reseau|maillage <id>]";
        let copies = self.copies_brique(vi)?;
        let decrire = |l: &[(&'static str, String, String, Option<bool>, String)]| -> String {
            if l.is_empty() {
                return "la brique ne garde aucune copie de procédure, de profil, de réseau ni de maillage".into();
            }
            l.iter().map(|(g, id, nom, etat, _)| format!("{g} {id} « {nom} » : {}", match etat {
                Some(true) => "à jour",
                Some(false) => "changé dans la bibliothèque",
                None => "absent de la bibliothèque",
            })).collect::<Vec<_>>().join("\n")
        };
        let cibles: Vec<&(&'static str, String, String, Option<bool>, String)> = match (genre, id) {
            (None, _) => return Ok(decrire(&copies)),
            (Some("tout"), _) => copies.iter().filter(|c| c.3 == Some(false)).collect(),
            (Some(g @ ("procedure" | "profil" | "reseau" | "maillage")), Some(id)) => {
                let c = copies.iter().find(|c| c.0 == g && c.1 == id).ok_or(format!("la brique ne garde pas de copie du {g} {id}"))?;
                match c.3 {
                    None => return Err(format!("{g} {id} absent de la bibliothèque : la brique garde sa copie")),
                    Some(true) => return Ok(format!("{g} {id} déjà à jour\n{}", decrire(&copies))),
                    Some(false) => vec![c],
                }
            }
            _ => return Err(usage.into()),
        };
        let choisie = self.verses[vi].edition.as_ref().and_then(|e| e.choisie.clone()).unwrap_or_default();
        let gestes: Vec<GesteRecette> = cibles
            .iter()
            .map(|(g, id, _, _, etape)| match *g {
                "procedure" => GesteRecette::MettreAJour(etape.clone()),
                "profil" => GesteRecette::MajProfil(choisie.clone(), id.clone()),
                "maillage" => GesteRecette::MajMaillage(etape.clone(), id.clone()),
                _ => GesteRecette::MajReseau(choisie.clone(), id.clone()),
            })
            .collect();
        let n = gestes.len();
        for g in gestes {
            self.geste_recette(vi, g)?;
        }
        Ok(format!("{n} copie{} mise{} à jour\n{}", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }, decrire(&self.copies_brique(vi)?)))
    }

    /// Pour le pilote : les recettes de la brique de la cellule active, lignes
    /// numérotées (0 : le titre), la ligne choisie marquée.
    pub(super) fn decrire_recette(&self) -> Result<String, String> {
        let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
        let e = self.verses[vi].edition.as_ref().ok_or("pas de copie de travail dans le verse de la cellule active (mode Modeleur, Étapes ou Recette)")?;
        let a = e.brique.csg.as_ref().ok_or("pas d'arbre CSG")?;
        let (choses, hors) = self.lire_recettes(vi).ok_or("pas d'arbre CSG")?;
        let sel = self.choix_recette(vi);
        let choisie = e.choisie.as_deref();
        let mut s = format!("recette de {} : {} choses, {hors} étapes hors de l'arbre, {} modifications\n", e.brique.nom, choses.len(), e.revision);
        for (n, c) in choses.iter().enumerate() {
            let et = &a.etapes[c.etape];
            let marque = match sel {
                Some(x) => x.partie == Partie::Titre && x.etape == et.id,
                None => choisie == Some(et.id.as_str()),
            };
            let genre = if c.racine { " [racine]" } else if c.libre { " [libre]" } else { "" };
            s += &format!("chose {} : {}{genre} ({}){}\n", n + 1, nom(et), et.id, if marque { " (choisie)" } else { "" });
            for (j, l) in c.lignes.iter().enumerate() {
                let (libelle, valeurs) = textes(a, &choses, l);
                let valeurs = match pastille(a, l) {
                    Some((p, _)) => format!("[{p}] {valeurs}"),
                    None => valeurs,
                };
                let (_, _, signe) = signe_de(l);
                let marque = match sel {
                    Some(x) => *x == l.choix(a, vi),
                    None => choisie == Some(a.etapes[l.etape()].id.as_str()),
                };
                let signe = if signe.is_empty() { String::new() } else { format!("{signe} ") };
                s += &format!("  {}. {signe}{libelle} : {valeurs}{}\n", j + 1, if marque { " (choisie)" } else { "" });
            }
        }
        if let Some(m) = &self.menu_recette {
            s += &format!("menu ouvert : {m:?}\n");
        }
        if let Some(x) = &self.avis_modeleur {
            s += &format!("avis : {x}\n");
        }
        Ok(s)
    }
}
