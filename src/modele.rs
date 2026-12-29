//! Le modèle de données de Briques : briques (arbre CSG, slots), méca (types de
//! slots, liaisons et leurs degrés de liberté), constructions, et le catalogue lu
//! dans le stockage (`stock`, docs/format-interne.md).
//!
//! Ces notions viennent de rBang (github.com/s1pierro/briques), qui reste un
//! exemple pour leurs traitements : les commentaires « comme rBang » le signalent.

use crate::draw::Color;
use std::path::PathBuf;
use std::sync::Arc;

/// Une étape d'un arbre CSG : une primitive, une opération booléenne ou une répétition.
#[derive(Clone, Debug, PartialEq)]
pub struct Etape {
    pub id: String,
    /// cube, sphere, cylinder, cone, roundedBox, union, subtract, intersect, repeat.
    pub genre: String,
    pub nom: String,
    /// Les paramètres numériques (x, y, z, r, h, segs, n, dx…).
    pub nombres: Vec<(String, f64)>,
    /// Les renvois à d'autres étapes (a, b, src).
    pub renvois: Vec<(String, String)>,
    /// Appliqués dans cet ordre par rBang : déplacer, tourner (en degrés), mettre à
    /// l'échelle.
    /// En f64, comme les paramètres et comme rBang (JavaScript) : en f32, un
    /// déplacement de -0,4 vaut -0,4000000059604645 et une face qui doit affleurer
    /// laisse une feuille de quelques nanomètres.
    pub translation: [f64; 3],
    pub rotation: [f64; 3],
    pub echelle: [f64; 3],
    pub visible: bool,
    /// Pour une étape `maillage` : l'id du maillage de l'arbre qu'elle montre.
    pub maillage: String,
    /// L'aspect de ses faces (vide : neutre), pour une primitive.
    pub aspect: String,
    /// Pour une étape `procedure` : l'id de la procédure de l'arbre qu'elle
    /// exécute, et ses valeurs (paramètre, valeur en texte, comme le script les
    /// reçoit). Son nombre `unite` : 1 mm du script en unités.
    pub procedure: String,
    pub valeurs: Vec<(String, String)>,
}

/// L'aspect d'une face : sa couleur et sa brillance (0 : mat, 1 : poli). Une chose
/// en porte un ; une soustraction imprime celui de l'outil (voir `csg`).
#[derive(Clone, Debug, PartialEq)]
pub struct Aspect {
    pub id: String,
    pub nom: String,
    pub couleur: Color,
    pub brillance: f64,
}

/// Les aspects d'un arbre, dans l'ordre de ses étapes : l'aspect `i` du moteur
/// (le canal `matiere` des faces) est le `i - 1`-ième ; 0 est neutre.
pub fn aspects_de(a: &Arbre) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for e in &a.etapes {
        if !e.aspect.is_empty() && !l.contains(&e.aspect) {
            l.push(e.aspect.clone());
        }
    }
    l
}

/// Les genres d'étape : ceux de rBang (`csg-utils.js`), et `maillage`, un maillage
/// importé (fichier OBJ) gardé dans la brique.
pub const GENRES: [&str; 13] = ["cube", "sphere", "cylinder", "cone", "roundedBox", "transition", "union", "subtract", "intersect", "xor", "repeat", "maillage", "procedure"];

/// Un maillage importé, fermé et bien orienté (vérifié à l'import, `import`) :
/// une primitive figée, la même à tous les niveaux de détail.
#[derive(Clone, Debug, PartialEq)]
pub struct Maillage {
    pub id: String,
    /// Le nom du fichier d'où il vient.
    pub source: String,
    pub sommets: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Etape {
    pub fn nombre(&self, cle: &str) -> Option<f64> {
        self.nombres.iter().find(|(k, _)| k == cle).map(|(_, v)| *v)
    }
}

/// Un arbre CSG : une liste plate d'étapes reliées par leurs identifiants.
#[derive(Clone, Debug, PartialEq)]
pub struct Arbre {
    pub racine: String,
    pub etapes: Vec<Etape>,
    /// Les maillages importés que des étapes `maillage` montrent.
    pub maillages: Vec<Arc<Maillage>>,
    /// La copie des procédures que des étapes `procedure` exécutent : la brique
    /// reste autonome sans la bibliothèque.
    pub procedures: Vec<Arc<crate::procedure::Procedure>>,
    /// La copie des profils que ses procédures reçoivent.
    pub profils: Vec<Arc<crate::profil::Profil>>,
    /// La copie des réseaux que ses procédures reçoivent.
    pub reseaux: Vec<Arc<crate::reseau::Reseau>>,
}

impl Arbre {
    pub fn profil(&self, id: &str) -> Option<&crate::profil::Profil> {
        self.profils.iter().find(|p| p.id == id).map(|p| p.as_ref())
    }

    /// Les profils que ses étapes `procedure` désignent, et ceux des sections de
    /// leurs réseaux (6.50 : copier les réseaux d'abord).
    pub fn profils_utilises(&self) -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        for e in self.etapes.iter().filter(|e| e.genre == "procedure") {
            if let Some(p) = self.procedure(&e.procedure) {
                let valeurs = crate::procedure::valeurs(p, &e.valeurs.iter().cloned().collect());
                let sections = crate::procedure::reseaux_de(p, &valeurs).into_iter().filter_map(|id| self.reseau(&id)).flat_map(|r| r.sections.iter().map(|s| s.profil.clone()).collect::<Vec<_>>());
                for id in crate::procedure::profils_de(p, &valeurs).into_iter().chain(sections) {
                    if !l.contains(&id) {
                        l.push(id);
                    }
                }
            }
        }
        l
    }

    /// Copie de la bibliothèque les profils désignés qui manquent à l'arbre, et
    /// oublie ceux qui ne servent plus.
    pub fn completer_profils(&mut self, bibliotheque: &[Arc<crate::profil::Profil>]) {
        let voulus = self.profils_utilises();
        self.profils.retain(|p| voulus.contains(&p.id));
        for id in voulus {
            if self.profil(&id).is_none() {
                if let Some(p) = bibliotheque.iter().find(|p| p.id == id) {
                    self.profils.push(p.clone());
                }
            }
        }
    }

    pub fn reseau(&self, id: &str) -> Option<&crate::reseau::Reseau> {
        self.reseaux.iter().find(|r| r.id == id).map(|r| r.as_ref())
    }

    /// Les réseaux que ses étapes `procedure` désignent.
    pub fn reseaux_utilises(&self) -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        for e in self.etapes.iter().filter(|e| e.genre == "procedure") {
            if let Some(p) = self.procedure(&e.procedure) {
                for id in crate::procedure::reseaux_de(p, &crate::procedure::valeurs(p, &e.valeurs.iter().cloned().collect())) {
                    if !l.contains(&id) {
                        l.push(id);
                    }
                }
            }
        }
        l
    }

    /// Copie de la bibliothèque les réseaux désignés qui manquent à l'arbre, et
    /// oublie ceux qui ne servent plus.
    pub fn completer_reseaux(&mut self, bibliotheque: &[Arc<crate::reseau::Reseau>]) {
        let voulus = self.reseaux_utilises();
        self.reseaux.retain(|r| voulus.contains(&r.id));
        for id in voulus {
            if self.reseau(&id).is_none() {
                if let Some(r) = bibliotheque.iter().find(|r| r.id == id) {
                    self.reseaux.push(r.clone());
                }
            }
        }
    }

    pub fn etape(&self, id: &str) -> Option<&Etape> {
        self.etapes.iter().find(|e| e.id == id)
    }

    pub fn maillage(&self, id: &str) -> Option<&Maillage> {
        self.maillages.iter().find(|m| m.id == id).map(|m| m.as_ref())
    }

    pub fn procedure(&self, id: &str) -> Option<&crate::procedure::Procedure> {
        self.procedures.iter().find(|p| p.id == id).map(|p| p.as_ref())
    }

    /// Les défauts de l'arbre : racine absente, renvoi vers une étape absente, genre
    /// inconnu. Vide si l'arbre est complet.
    pub fn defauts(&self) -> Vec<String> {
        let mut d = Vec::new();
        if self.etape(&self.racine).is_none() {
            d.push(format!("racine {} absente", self.racine));
        }
        for e in &self.etapes {
            if !GENRES.contains(&e.genre.as_str()) {
                d.push(format!("{} : genre inconnu « {} »", e.nom, e.genre));
            }
            for (k, v) in &e.renvois {
                if self.etape(v).is_none() {
                    d.push(format!("{} : {k} renvoie à {v}, absente", e.nom));
                }
            }
            if e.genre == "maillage" && self.maillage(&e.maillage).is_none() {
                d.push(format!("{} : maillage {} absent", e.nom, e.maillage));
            }
        }
        d
    }

    /// Le nombre d'étapes de chaque genre, dans l'ordre de `GENRES`, puis les inconnus.
    pub fn compte(&self) -> Vec<(String, usize)> {
        let mut c: Vec<(String, usize)> = Vec::new();
        for e in &self.etapes {
            match c.iter_mut().find(|(g, _)| *g == e.genre) {
                Some((_, n)) => *n += 1,
                None => c.push((e.genre.clone(), 1)),
            }
        }
        c.sort_by_key(|(g, _)| GENRES.iter().position(|x| x == g).unwrap_or(GENRES.len()));
        c
    }
}

/// Un point d'attache d'une brique.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: String,
    pub type_id: String,
    /// Dans le repère CSG de la brique (celui des étapes) ; en f64 comme rBang.
    pub position: [f64; 3],
    /// x, y, z, w.
    pub quaternion: [f64; 4],
    /// Les répétitions (`repeats` de rBang) : le slot est recopié `nombre` fois au
    /// pas donné ; plusieurs répétitions font une grille.
    pub repetitions: Vec<Repetition>,
}

/// Une répétition d'un slot : `nombre` slots, décalés de `pas` l'un après l'autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Repetition {
    pub nombre: u32,
    pub pas: [f64; 3],
}

impl Slot {
    /// Le nombre de slots qu'il donne, répétitions étendues.
    pub fn compte(&self) -> usize {
        self.repetitions.iter().map(|r| r.nombre.max(1) as usize).product()
    }

    /// Les slots qu'il donne, répétitions étendues comme `expandSlots` de rBang :
    /// produit des répétitions, la dernière variant le plus vite ; un slot répété
    /// porte l'id `<id>#i_j`.
    pub fn etendre(&self) -> Vec<(String, [f64; 3])> {
        let comptes: Vec<u32> = self.repetitions.iter().map(|r| r.nombre.max(1)).collect();
        if comptes.iter().all(|&n| n <= 1) {
            return vec![(self.id.clone(), self.position)];
        }
        let mut out = Vec::with_capacity(self.compte());
        let mut idx = vec![0u32; comptes.len()];
        loop {
            let mut p = self.position;
            for (a, r) in self.repetitions.iter().enumerate() {
                for (i, x) in p.iter_mut().enumerate() {
                    *x += r.pas[i] * idx[a] as f64;
                }
            }
            out.push((format!("{}#{}", self.id, idx.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("_")), p));
            let mut a = comptes.len();
            loop {
                if a == 0 {
                    return out;
                }
                a -= 1;
                idx[a] += 1;
                if idx[a] < comptes[a] {
                    break;
                }
                idx[a] = 0;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brique {
    pub id: String,
    pub nom: String,
    /// Les tags de la brique (4.60), dans l'ordre où on les a donnés : ses familles.
    pub tags: Vec<String>,
    /// Sa place dans l'arbre du panneau Briques (7.40) : un chemin de branches
    /// séparées par « / », « Technic/Poutres » ; vide : non classée.
    pub famille: String,
    pub couleur: Color,
    /// Le nom de la forme (`shapeRef`).
    pub forme: String,
    pub slots: Vec<Slot>,
    pub csg: Option<Arbre>,
    /// Quand il a changé pour la dernière fois (date ISO).
    pub modifiee: String,
    /// Pour une copie faite dans le modeleur : l'id de la brique copiée (vide
    /// sinon).
    pub origine: String,
    /// L'aspect de toute la brique (vide : celui de la composition de ses choses).
    pub aspect: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeSlot {
    pub id: String,
    pub nom: String,
    /// Quand il a changé pour la dernière fois (date ISO).
    pub modifiee: String,
}

/// Un degré de liberté d'une liaison.
#[derive(Clone, Debug, PartialEq)]
pub struct Ddl {
    /// rotation ou translation.
    pub genre: String,
    pub axe: [f32; 3],
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub pas: Option<f32>,
    /// `damping` de rBang (degrés de liberté en simulation seulement).
    pub amortissement: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Liaison {
    pub id: String,
    pub nom: String,
    /// `weld` pour une liaison soudée ; vide sinon.
    pub genre: String,
    /// Les couples de types de slots qui s'emboîtent par cette liaison.
    pub paires: Vec<(String, String)>,
    /// Les degrés de liberté en simulation (`dof`) et à l'assemblage (`asmDof`).
    pub ddl: Vec<Ddl>,
    pub ddl_assemblage: Vec<Ddl>,
    /// Quand il a changé pour la dernière fois (date ISO).
    pub modifiee: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meca {
    pub types: Vec<TypeSlot>,
    pub liaisons: Vec<Liaison>,
}

impl Meca {
    pub fn nom_type(&self, id: &str) -> Option<&str> {
        self.types.iter().find(|t| t.id == id).map(|t| t.nom.as_str())
    }
}

/// Une brique posée dans une construction.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub id: String,
    pub brique: String,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Construction {
    pub id: String,
    pub nom: String,
    pub modifiee: String,
    pub instances: Vec<Instance>,
    /// Les briques embarquées (seulement celles qui sont posées), les types de
    /// slots et les liaisons.
    pub briques: Vec<Brique>,
    pub types: Vec<TypeSlot>,
    pub liaisons: Vec<Liaison>,
    /// Les aspects qu'utilisent ses briques embarquées.
    pub aspects: Vec<Aspect>,
    /// L'instance dont la classe d'équivalence est le bâti (3.90) : elle ne bouge
    /// jamais quand le mécanisme joue. Vide : la classe qui a le plus de briques.
    pub bati: String,
}

/// Une couleur `#rrggbb` (le dièse est facultatif) ; rien si elle est mal écrite.
pub fn couleur_stricte(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    let c = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    match (h.len(), c(0), c(2), c(4)) {
        (6, Some(r), Some(g), Some(b)) => Some([r, g, b, 255]),
        _ => None,
    }
}

/// La teinte (0 à 360°), la saturation et la luminosité (0 à 1) d'une couleur.
pub fn tsl(c: Color) -> [f32; 3] {
    let [r, g, b] = [c[0], c[1], c[2]].map(|x| x as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return [0.0, 0.0, l];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6);
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    [h, s.min(1.0), l]
}

/// La couleur d'une teinte (0 à 360°), d'une saturation et d'une luminosité (0 à 1).
pub fn de_tsl([h, s, l]: [f32; 3]) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(r), q(g), q(b), 255]
}

/// Le nom courant d'une couleur : rouge, gris, brun…
pub fn nom_couleur(c: Color) -> &'static str {
    let [h, s, l] = tsl(c);
    if l < 0.12 {
        "noir"
    } else if l > 0.92 {
        "blanc"
    } else if s < 0.15 {
        "gris"
    } else if (15.0..45.0).contains(&h) && l < 0.45 {
        "brun"
    } else if !(15.0..345.0).contains(&h) {
        "rouge"
    } else if h < 45.0 {
        "orange"
    } else if h < 70.0 {
        "jaune"
    } else if h < 165.0 {
        "vert"
    } else if h < 190.0 {
        "cyan"
    } else if h < 255.0 {
        "bleu"
    } else if h < 290.0 {
        "violet"
    } else {
        "rose"
    }
}

/// L'aspect satiné tiré d'une couleur de brique d'avant la 0.58 : son id dit sa
/// couleur (`as-9e0000`), il se refait donc à l'identique où il manque.
pub fn aspect_de_couleur(c: Color) -> Aspect {
    let hex = format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    Aspect { id: format!("as-{hex}"), nom: format!("{} {hex}", nom_couleur(c)), couleur: c, brillance: 0.3 }
}

/// La couleur d'un id d'aspect tiré d'une couleur (`as-9e0000`).
pub fn couleur_d_aspect(id: &str) -> Option<Color> {
    id.strip_prefix("as-").filter(|h| h.len() == 6).and_then(couleur_stricte)
}

/// `#rrggbb` en couleur ; gris si illisible.
pub fn couleur(s: &str) -> Color {
    let h = s.trim_start_matches('#');
    let c = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    match (h.len(), c(0), c(2), c(4)) {
        (6, Some(r), Some(g), Some(b)) => [r, g, b, 255],
        _ => [0x80, 0x80, 0x80, 255],
    }
}

/// Le catalogue : ce qu'on a lu dans le stockage de Briques.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub dossier: PathBuf,
    /// Les briques gardées (avec leur arbre CSG), et celles mises de côté.
    pub briques: Vec<Brique>,
    pub sans_csg: Vec<Brique>,
    pub meca: Option<Meca>,
    /// Les constructions du stockage de Briques, et les fichiers refusés à la
    /// lecture (nom, motif).
    pub constructions: Vec<Construction>,
    pub refus: Vec<(String, String)>,
    /// Les aspects de faces (`Briques/aspects`), et les couleurs proposées pour
    /// les régler (`Briques/palette.txt`).
    pub aspects: Vec<Aspect>,
    pub palette: Vec<Color>,
    /// Les procédures (`Briques/procedures`).
    pub procedures: Vec<crate::procedure::Procedure>,
    /// Les profils (`Briques/profils`).
    pub profils: Vec<Arc<crate::profil::Profil>>,
    /// Les réseaux de sommets et d'arêtes (`Briques/reseaux`).
    pub reseaux: Vec<Arc<crate::reseau::Reseau>>,
    /// Les maillages à nettoyer (`Briques/maillages`, 5.10).
    pub maillages: Vec<Arc<crate::maille::Maille>>,
}

impl Catalogue {
    /// Le catalogue tiré du stockage de Briques : ses briques, sa méca et ses
    /// constructions.
    pub fn du_stock(st: &crate::stock::Stock) -> Catalogue {
        let mut c = Catalogue { dossier: st.racine.clone(), ..Default::default() };
        let briques = st.briques();
        let (garder, cote): (Vec<Brique>, Vec<Brique>) = briques.objets.into_iter().partition(|x| x.csg.is_some());
        c.briques = garder;
        c.sans_csg = cote;
        let (types, liaisons) = (st.types_slots(), st.liaisons());
        c.meca = Some(Meca { types: types.objets, liaisons: liaisons.objets });
        let constructions = st.constructions();
        c.constructions = constructions.objets;
        let aspects = st.aspects();
        c.aspects = aspects.objets;
        c.palette = st.palette(&c.aspects);
        c.procedures = st.procedures();
        let profils = st.profils();
        c.profils = profils.objets.into_iter().map(Arc::new).collect();
        c.refus.extend(aspects.refus.into_iter().map(|(f, e)| (format!("aspects/{f}"), e)));
        c.refus.extend(profils.refus.into_iter().map(|(f, e)| (format!("profils/{f}"), e)));
        let reseaux = st.reseaux();
        c.reseaux = reseaux.objets.into_iter().map(Arc::new).collect();
        c.refus.extend(reseaux.refus.into_iter().map(|(f, e)| (format!("reseaux/{f}"), e)));
        let maillages = st.maillages();
        c.maillages = maillages.objets.into_iter().map(Arc::new).collect();
        c.refus.extend(maillages.refus.into_iter().map(|(f, e)| (format!("maillages/{f}"), e)));
        for (dossier, refus) in [("briques", briques.refus), ("meca/slots", types.refus), ("meca/liaisons", liaisons.refus), ("constructions", constructions.refus)] {
            c.refus.extend(refus.into_iter().map(|(f, e)| (format!("{dossier}/{f}"), e)));
        }
        c
    }

    pub fn aspect(&self, id: &str) -> Option<&Aspect> {
        self.aspects.iter().find(|a| a.id == id)
    }

    /// Une brique par son id : dans le catalogue, mises de côté comprises.
    pub fn brique(&self, id: &str) -> Option<&Brique> {
        self.briques().iter().chain(&self.sans_csg).find(|b| b.id == id)
    }

    pub fn briques(&self) -> &[Brique] {
        &self.briques
    }

    pub fn meca(&self) -> Option<&Meca> {
        self.meca.as_ref()
    }

    /// Le nom d'un type de slot, ou son identifiant s'il n'est pas dans la méca.
    pub fn nom_type<'a>(&'a self, id: &'a str) -> &'a str {
        self.meca().and_then(|m| m.nom_type(id)).unwrap_or(id)
    }

    /// Les types de slots utilisés par les briques ou les liaisons mais absents de la
    /// méca, avec les briques qui s'en servent.
    pub fn types_inconnus(&self) -> Vec<(String, Vec<String>)> {
        let Some(m) = self.meca() else { return Vec::new() };
        let mut r: Vec<(String, Vec<String>)> = Vec::new();
        let mut noter = |t: &str, b: Option<&str>| {
            if m.nom_type(t).is_some() || t.is_empty() {
                return;
            }
            let i = match r.iter().position(|(x, _)| x == t) {
                Some(i) => i,
                None => {
                    r.push((t.to_string(), Vec::new()));
                    r.len() - 1
                }
            };
            if let Some(b) = b {
                if !r[i].1.iter().any(|x| x == b) {
                    r[i].1.push(b.to_string());
                }
            }
        };
        for b in self.briques() {
            for s in &b.slots {
                noter(s.type_id.as_str(), Some(b.nom.as_str()));
            }
        }
        for l in &m.liaisons {
            for (a, b) in &l.paires {
                noter(a, None);
                noter(b, None);
            }
        }
        r
    }

    /// Les briques posées dans la construction `c`, par nombre d'instances : (nom,
    /// nombre, a son arbre CSG). Une brique est cherchée parmi celles que la
    /// construction embarque, puis dans le catalogue (mises de côté comprises).
    pub fn posees(&self, c: &Construction) -> Vec<(String, usize, bool)> {
        let mut r: Vec<(String, usize, bool, String)> = Vec::new();
        for i in &c.instances {
            if let Some(e) = r.iter_mut().find(|e| e.3 == i.brique) {
                e.1 += 1;
                continue;
            }
            let b = c.briques.iter().chain(self.briques()).chain(&self.sans_csg).find(|b| b.id == i.brique);
            let nom = b.map(|b| b.nom.clone()).unwrap_or_else(|| i.brique.clone());
            r.push((nom, 1, b.is_some_and(|b| b.csg.is_some()), i.brique.clone()));
        }
        r.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        r.into_iter().map(|(n, k, c, _)| (n, k, c)).collect()
    }

    /// Un résumé en texte, pour le pilote.
    pub fn resume(&self) -> String {
        let mut r = format!("dossier {}\n", self.dossier.display());
        r += &format!("briques : {} avec CSG, {} mises de côté\n", self.briques.len(), self.sans_csg.len());
        if let Some(m) = &self.meca {
            r += &format!("méca : {} types de slots, {} liaisons\n", m.types.len(), m.liaisons.len());
        }
        let inconnus = self.types_inconnus();
        if !inconnus.is_empty() {
            r += &format!("types de slots inconnus : {}\n", inconnus.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", "));
        }
        r += &format!("constructions : {}\n", self.constructions.len());
        for k in &self.constructions {
            r += &format!("  {} ({}) : {} briques posées\n", k.nom, k.id, k.instances.len());
        }
        for (f, e) in &self.refus {
            r += &format!("refusé : {f} : {e}\n");
        }
        for b in self.briques() {
            let d = b.csg.as_ref().map(|a| a.defauts()).unwrap_or_default();
            if !d.is_empty() {
                r += &format!("arbre de {} : {}\n", b.nom, d.join(" ; "));
            }
        }
        r
    }
}

/// Les tags écrits dans un champ (4.60) : séparés par des virgules, sans blancs
/// en trop, sans vides ni doublons (casse comprise).
/// Une famille (7.40) écrite à la main : chaque branche sans espaces en trop,
/// les branches vides retirées (« Technic / / Poutres » → « Technic/Poutres »).
pub fn lire_famille(texte: &str) -> String {
    texte.split('/').map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("/")
}

pub fn lire_tags(texte: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for t in texte.split(',') {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() && !v.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
            v.push(t);
        }
    }
    v
}
