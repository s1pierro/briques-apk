//! Le pavage de l'espace de travail en cellules : le « Full flow » de Flow
//! (`flow/src/surface.rs`), sans les fenêtres libres.
//!
//! - La surface est un arbre : une cellule, ou un partage en deux (côte à côte ou l'une
//!   sur l'autre) selon une proportion. Chaque cellule a un identifiant stable et un
//!   mode, que l'application interprète (visualisation, assemblage…).
//! - Chaque cellule a une seule barre, en bas : l'icône et le nom de son mode, à la
//!   couleur d'accent, puis la ligne d'état laissée à l'application, l'étiquette (le
//!   nom de son verse) et la poignée dans le coin.
//! - **Menu du mode** (toucher l'icône ou le nom du mode) : le choix du mode, le partage
//!   en deux moitiés, côte à côte ou l'une sur l'autre (la nouvelle cellule garde le
//!   mode, `Changement::Partagee`), et la fermeture. La voisine reprend la place d'une
//!   cellule fermée ; la dernière ne se ferme pas.
//! - **Menu de l'étiquette** (toucher le nom du verse) : la liste que l'application
//!   donne (les verses), l'actuel en accent, puis « Nouveau verse ». Le choix revient à
//!   l'application par `dessus`.
//! - **Redimensionner** : tirer la poignée du coin. Elle déplace le bord droit et le bord
//!   bas de la cellule (les partages les plus proches qui les portent), de 10 à 90 %.
//!   Elle montre un point, et un tiret le long de chaque bord qu'elle peut déplacer.
//!
//! L'application appelle `frame` (disposition, barres, gestes) avant de dessiner le
//! contenu des cellules, puis `dessus` (le menu ouvert), qui passe au-dessus de tout.
//! Les changements se lisent avec `changements`.

use crate::draw::Rect;
use crate::ui::{id, sub_id, Id, Sense};
use crate::widgets::{Cx, Icon};

/// L'identifiant stable d'une cellule.
pub type CelluleId = u64;

/// Hauteur de la barre et des lignes du menu, en part de la taille des commandes du
/// thème.
const BARRE: f32 = 0.75;
const MENU_LIGNE: f32 = 0.875;
const MENU_LARGE: f32 = 220.0;
/// Bornes d'une proportion.
const MIN: f32 = 0.1;
const MAX: f32 = 0.9;

const TITRE_ID: Id = id("surface/titre");
const ETIQUETTE_ID: Id = id("surface/etiquette");
const POIGNEE_ID: Id = id("surface/poignee");
const FOND_MENU: Id = id("surface/fond-menu");
const LIGNE_MENU: Id = id("surface/ligne-menu");
const PARTAGE_ID: Id = id("surface/partage");
const DEFILE_ID: Id = id("surface/menu-defile");
const CORBEILLE_ID: Id = id("surface/corbeille");

/// Le sens d'un partage : `Colonnes`, côte à côte (la première à gauche) ; `Lignes`,
/// l'une sur l'autre (la première en haut).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sens {
    Colonnes,
    Lignes,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Noeud {
    Cellule { id: CelluleId, mode: u32 },
    Partage { sens: Sens, ratio: f32, a: Box<Noeud>, b: Box<Noeud> },
}

/// Une cellule à l'écran : tout son cadre, son contenu (au-dessus de la barre), sa
/// barre, et dans la barre le titre (le mode), la ligne d'état laissée à
/// l'application et l'étiquette (le verse).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placee {
    pub id: CelluleId,
    pub mode: u32,
    pub cadre: Rect,
    pub contenu: Rect,
    pub barre: Rect,
    pub titre: Rect,
    pub etat: Rect,
    pub etiquette: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Changement {
    /// `de` s'est partagée ; `nouvelle` est née, avec le même mode.
    Partagee { de: CelluleId, nouvelle: CelluleId },
    /// `id` s'est fermée ; les cellules `grandies` ont pris sa place.
    Fermee { id: CelluleId, grandies: Vec<CelluleId> },
    Mode { id: CelluleId, mode: u32 },
}

/// Ce qu'on a choisi dans le menu de l'étiquette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choix {
    /// La ligne `i` de la liste donnée par l'application.
    Element(usize),
    Nouveau,
    /// Supprimer la ligne `i` (touchée par sa corbeille, puis confirmée).
    Supprimer(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Menu {
    Mode,
    Etiquette,
}

/// Ce qu'une ligne du menu fait.
#[derive(Clone, Copy, PartialEq)]
enum Clic {
    Element(usize),
    Partage(Sens),
    /// La ligne fixe `j`.
    Action(usize),
    /// La corbeille de la ligne `i`.
    Corbeille(usize),
}

pub struct Surface {
    pub racine: Noeud,
    suivant: CelluleId,
    /// La poignée tirée : sa cellule, et l'écart du doigt aux bords droit et bas.
    tirage: Option<(CelluleId, f32, f32)>,
    menu: Option<(CelluleId, Menu)>,
    /// Le défilement de la liste du menu ouvert : son ouverture et le décalage (px).
    menu_defile: (Option<(CelluleId, Menu)>, f32),
    /// Dans le menu de l'étiquette, le choix qui attend sa confirmation, et ce
    /// qu'il supprimerait.
    /// (`None` : fermer la cellule.)
    confirmer: Option<(Option<Choix>, String)>,
    rect: Rect,
    placees: Vec<Placee>,
    changements: Vec<Changement>,
    /// La dernière cellule dont on a touché la barre.
    pub touchee: Option<CelluleId>,
}

/// Les deux parts d'un rectangle partagé.
fn couper(r: Rect, sens: Sens, ratio: f32) -> (Rect, Rect) {
    match sens {
        Sens::Colonnes => {
            let w = (r.w * ratio).round();
            (Rect::new(r.x, r.y, w, r.h), Rect::new(r.x + w, r.y, r.w - w, r.h))
        }
        Sens::Lignes => {
            let h = (r.h * ratio).round();
            (Rect::new(r.x, r.y, r.w, h), Rect::new(r.x, r.y + h, r.w, r.h - h))
        }
    }
}

impl Noeud {
    fn disposer(&self, r: Rect, out: &mut Vec<(CelluleId, u32, Rect)>) {
        match self {
            Noeud::Cellule { id, mode } => out.push((*id, *mode, r)),
            Noeud::Partage { sens, ratio, a, b } => {
                let (ra, rb) = couper(r, *sens, *ratio);
                a.disposer(ra, out);
                b.disposer(rb, out);
            }
        }
    }

    fn ids(&self, v: &mut Vec<CelluleId>) {
        match self {
            Noeud::Cellule { id, .. } => v.push(*id),
            Noeud::Partage { a, b, .. } => {
                a.ids(v);
                b.ids(v);
            }
        }
    }

    fn max_id(&self) -> CelluleId {
        match self {
            Noeud::Cellule { id, .. } => *id,
            Noeud::Partage { a, b, .. } => a.max_id().max(b.max_id()),
        }
    }

    fn compte(&self) -> usize {
        match self {
            Noeud::Cellule { .. } => 1,
            Noeud::Partage { a, b, .. } => a.compte() + b.compte(),
        }
    }

    /// Déplace les bords droit et bas de la cellule `f` vers (x, y) : pour chaque axe,
    /// le partage le plus profond où `f` est dans la première part. `fait` : les axes
    /// déjà servis (colonnes, lignes). Renvoie vrai si `f` est dans ce nœud.
    fn tirer(&mut self, r: Rect, f: CelluleId, x: f32, y: f32, mini: f32, fait: &mut (bool, bool)) -> bool {
        let Noeud::Partage { sens, ratio, a, b } = self else {
            return matches!(self, Noeud::Cellule { id, .. } if *id == f);
        };
        let (ra, rb) = couper(r, *sens, *ratio);
        if a.tirer(ra, f, x, y, mini, fait) {
            let (pos, debut, long, deja) = match sens {
                Sens::Colonnes => (x, r.x, r.w, &mut fait.0),
                Sens::Lignes => (y, r.y, r.h, &mut fait.1),
            };
            if !*deja && long > 0.0 {
                *deja = true;
                // Chaque part garde au moins `mini` pixels, si la place le permet
                let m = (mini / long).min(0.5);
                *ratio = ((pos - debut) / long).clamp(MIN.max(m), MAX.min(1.0 - m));
            }
            true
        } else {
            b.tirer(rb, f, x, y, mini, fait)
        }
    }

    /// Les axes sur lesquels la poignée de `f` a prise : (colonnes, lignes).
    fn prises(&self, f: CelluleId) -> Option<(bool, bool)> {
        match self {
            Noeud::Cellule { id, .. } => (*id == f).then_some((false, false)),
            Noeud::Partage { sens, a, b, .. } => {
                if let Some((c, l)) = a.prises(f) {
                    Some(match sens {
                        Sens::Colonnes => (true, l),
                        Sens::Lignes => (c, true),
                    })
                } else {
                    b.prises(f)
                }
            }
        }
    }

    fn ecrire(&self, s: &mut String, nom: &dyn Fn(u32) -> String) {
        match self {
            Noeud::Cellule { id, mode } => s.push_str(&format!("C{id}:{}", nom(*mode))),
            Noeud::Partage { sens, ratio, a, b } => {
                s.push_str(if *sens == Sens::Colonnes { "colonnes" } else { "lignes" });
                s.push_str(&format!(" {ratio:.4}("));
                a.ecrire(s, nom);
                s.push_str(", ");
                b.ecrire(s, nom);
                s.push(')');
            }
        }
    }

    /// Relit `ecrire` au début de `s`, qui avance d'autant ; rien si le texte ne se
    /// tient pas. `mode_de` retrouve le mode d'après son nom.
    fn lire(s: &mut &str, mode_de: &dyn Fn(&str) -> Option<u32>) -> Option<Noeud> {
        fn mot<'a>(s: &mut &'a str, garder: fn(char) -> bool) -> &'a str {
            *s = s.trim_start();
            let n = s.find(|c: char| !garder(c)).unwrap_or(s.len());
            let (m, reste) = s.split_at(n);
            *s = reste;
            m
        }
        fn signe(s: &mut &str, c: char) -> Option<()> {
            *s = s.trim_start().strip_prefix(c)?;
            Some(())
        }
        let tete = mot(s, |c| c.is_ascii_alphanumeric());
        let sens = match tete {
            "colonnes" => Sens::Colonnes,
            "lignes" => Sens::Lignes,
            _ => {
                let id = tete.strip_prefix('C')?.parse().ok()?;
                signe(s, ':')?;
                let mode = mode_de(mot(s, |c| c.is_alphanumeric() || c == '-' || c == '_'))?;
                return Some(Noeud::Cellule { id, mode });
            }
        };
        let ratio = mot(s, |c| c.is_ascii_digit() || c == '.').parse::<f32>().ok()?.clamp(MIN, MAX);
        signe(s, '(')?;
        let a = Noeud::lire(s, mode_de)?;
        signe(s, ',')?;
        let b = Noeud::lire(s, mode_de)?;
        signe(s, ')')?;
        Some(Noeud::Partage { sens, ratio, a: Box::new(a), b: Box::new(b) })
    }
}

impl Surface {
    /// Une seule cellule, avec ce mode.
    pub fn new(mode: u32) -> Surface {
        Surface::de(Noeud::Cellule { id: 1, mode })
    }

    fn de(racine: Noeud) -> Surface {
        Surface { suivant: racine.max_id() + 1, racine, tirage: None, menu: None, menu_defile: (None, 0.0), confirmer: None, rect: Rect::default(), placees: Vec::new(), changements: Vec::new(), touchee: None }
    }

    /// Les cellules dans le rectangle `r` : identifiant, mode et cadre.
    pub fn disposer(&self, r: Rect) -> Vec<(CelluleId, u32, Rect)> {
        let mut out = Vec::new();
        self.racine.disposer(r, &mut out);
        out
    }

    pub fn nombre(&self) -> usize {
        self.racine.compte()
    }

    /// Les cellules placées à la dernière image.
    pub fn placees(&self) -> &[Placee] {
        &self.placees
    }

    /// La cellule dont le contenu contient (x, y), à la dernière image.
    pub fn cellule_en(&self, x: f32, y: f32) -> Option<&Placee> {
        self.placees.iter().find(|p| p.contenu.contains(x, y))
    }

    pub fn mode(&self, f: CelluleId) -> Option<u32> {
        let mut out = Vec::new();
        self.racine.disposer(Rect::default(), &mut out);
        out.into_iter().find(|c| c.0 == f).map(|c| c.1)
    }

    /// Change le mode d'une cellule.
    pub fn changer_mode(&mut self, f: CelluleId, nouveau: u32) {
        fn changer(n: &mut Noeud, f: CelluleId, nouveau: u32) -> bool {
            match n {
                Noeud::Cellule { id, mode } if *id == f => {
                    *mode = nouveau;
                    true
                }
                Noeud::Cellule { .. } => false,
                Noeud::Partage { a, b, .. } => changer(a, f, nouveau) || changer(b, f, nouveau),
            }
        }
        if changer(&mut self.racine, f, nouveau) {
            self.changements.push(Changement::Mode { id: f, mode: nouveau });
        }
    }

    /// Partage la cellule `f` en deux moitiés : elle garde la première (à gauche, ou en
    /// haut) et la nouvelle, avec le même mode, prend la seconde. Renvoie son
    /// identifiant.
    pub fn partager(&mut self, f: CelluleId, sens: Sens) -> Option<CelluleId> {
        let nouvelle = self.suivant;
        fn remplacer(n: &mut Noeud, f: CelluleId, sens: Sens, nouvelle: CelluleId) -> bool {
            match n {
                Noeud::Cellule { id, mode } if *id == f => {
                    let mode = *mode;
                    let (a, b) = (Box::new(Noeud::Cellule { id: f, mode }), Box::new(Noeud::Cellule { id: nouvelle, mode }));
                    *n = Noeud::Partage { sens, ratio: 0.5, a, b };
                    true
                }
                Noeud::Cellule { .. } => false,
                Noeud::Partage { a, b, .. } => remplacer(a, f, sens, nouvelle) || remplacer(b, f, sens, nouvelle),
            }
        }
        if !remplacer(&mut self.racine, f, sens, nouvelle) {
            return None;
        }
        self.suivant += 1;
        self.changements.push(Changement::Partagee { de: f, nouvelle });
        Some(nouvelle)
    }

    /// Ferme la cellule `f` : sa voisine reprend la place. La dernière ne se ferme pas.
    pub fn fermer(&mut self, f: CelluleId) -> bool {
        fn oter(n: &mut Noeud, f: CelluleId) -> Option<Vec<CelluleId>> {
            let Noeud::Partage { a, b, .. } = n else { return None };
            let reste = if matches!(**a, Noeud::Cellule { id, .. } if id == f) {
                Some(std::mem::replace(&mut **b, Noeud::Cellule { id: 0, mode: 0 }))
            } else if matches!(**b, Noeud::Cellule { id, .. } if id == f) {
                Some(std::mem::replace(&mut **a, Noeud::Cellule { id: 0, mode: 0 }))
            } else {
                None
            };
            match reste {
                Some(r) => {
                    let mut grandies = Vec::new();
                    r.ids(&mut grandies);
                    *n = r;
                    Some(grandies)
                }
                None => oter(a, f).or_else(|| oter(b, f)),
            }
        }
        let Some(grandies) = oter(&mut self.racine, f) else { return false };
        if self.menu.is_some_and(|m| m.0 == f) {
            self.menu = None;
        }
        self.changements.push(Changement::Fermee { id: f, grandies });
        true
    }

    /// Les changements depuis le dernier appel.
    pub fn changements(&mut self) -> Vec<Changement> {
        std::mem::take(&mut self.changements)
    }

    /// La disposition en texte, par exemple `colonnes 0.5000(C1:0, C2:0)`.
    pub fn ecrire(&self) -> String {
        self.ecrire_avec(&|m| m.to_string())
    }

    /// La disposition en texte, chaque mode écrit par `nom` (par exemple
    /// `colonnes 0.5000(C1:visualisation, C2:visualisation)`).
    pub fn ecrire_avec(&self, nom: &dyn Fn(u32) -> String) -> String {
        let mut s = String::new();
        self.racine.ecrire(&mut s, nom);
        s
    }

    /// Relit `ecrire_avec` : `mode_de` retrouve le mode d'après son nom. Rien si le
    /// texte ne se tient pas, ou si deux cellules ont le même identifiant.
    pub fn lire_avec(texte: &str, mode_de: &dyn Fn(&str) -> Option<u32>) -> Option<Surface> {
        let mut s = texte.trim();
        let racine = Noeud::lire(&mut s, mode_de)?;
        if !s.trim().is_empty() {
            return None;
        }
        let mut ids: Vec<CelluleId> = Vec::new();
        let mut out = Vec::new();
        racine.disposer(Rect::default(), &mut out);
        for (id, _, _) in out {
            if id == 0 || ids.contains(&id) {
                return None;
            }
            ids.push(id);
        }
        Some(Surface::de(racine))
    }

    /// Une cellule dans son cadre : sa barre en bas, le titre, la ligne d'état,
    /// l'étiquette, la poignée.
    /// `etat` : la barre garde, entre le titre et l'étiquette, la place d'une icône
    /// d'état (le titre se réduit d'abord à son icône).
    fn placer(cx: &mut Cx, id: CelluleId, mode: u32, c: Rect, nom: &str, etiquette: &str, etat: bool) -> Placee {
        let d = cx.dp;
        let hb = (BARRE * cx.commande()).round();
        let bh = hb.min(c.h / 2.0);
        let b = Rect::new(c.x, c.y + c.h - bh, c.w, bh);
        let ic = (bh * 0.6).round();
        let poignee_x = (b.x + b.w - bh).max(b.x);
        let place = poignee_x - b.x;
        // Le titre entier, sinon son icône seule ; l'étiquette prend ce qui reste
        let entier = 8.0 * d + ic + 6.0 * d + cx.measure(nom, 14.0) + 10.0 * d;
        let veut = if etiquette.is_empty() { 0.0 } else { cx.measure(etiquette, 13.5) + 16.0 * d };
        let reserve = if etat { bh } else { 0.0 };
        let tw = if entier + veut + reserve <= place { entier } else { (16.0 * d + ic).min(place) };
        let ew = veut.min(place - tw - reserve).max(0.0);
        let titre = Rect::new(b.x, b.y, tw, bh);
        let etiquette = Rect::new(poignee_x - ew, b.y, ew, bh);
        let etat = Rect::new(titre.x + titre.w, b.y, (etiquette.x - titre.x - titre.w).max(0.0), bh);
        Placee { id, mode, cadre: c, contenu: Rect::new(c.x, c.y, c.w, c.h - bh), barre: b, titre, etat, etiquette }
    }

    /// La barre d'une cellule : le fond, le titre qui ouvre le menu du mode, l'étiquette
    /// qui ouvre le sien. `active` : un trait d'accent sur la barre.
    fn dessiner_barre(&mut self, cx: &mut Cx, p: &Placee, nom: &str, icone: Icon, etiquette: &str, active: bool) {
        let (d, col) = (cx.dp, cx.couleurs());
        let b = p.barre;
        let k = p.id as usize;
        let ic = (b.h * 0.6).round();
        cx.dl.rrect(b, 0.0, col.surface);
        let trait_ = if active { Rect::new(b.x, b.y, b.w, 2.0 * d) } else { Rect::new(b.x, b.y, b.w, d.max(1.0)) };
        cx.dl.rrect(trait_, 0.0, if active { col.accent } else { col.ligne });
        // Toucher le titre ou l'étiquette ouvre leur menu, ou le referme
        for (zone, ik, quoi) in [(p.titre, TITRE_ID, Menu::Mode), (p.etiquette, ETIQUETTE_ID, Menu::Etiquette)] {
            if zone.w < 1.0 {
                continue;
            }
            let tk = sub_id(ik, k);
            cx.ui.region_add(tk, zone, Sense::Click { scroll: None });
            if cx.ui.clicked(tk) {
                self.touchee = Some(p.id);
                self.menu = if self.menu == Some((p.id, quoi)) { None } else { Some((p.id, quoi)) };
                self.confirmer = None;
            }
            if self.menu == Some((p.id, quoi)) || cx.ui.pressed(tk) {
                cx.dl.rrect(zone.inset(3.0 * d), cx.theme.rayon(zone.h - 6.0 * d), col.puce);
            }
        }
        cx.clip(Some(p.titre));
        cx.icon(Rect::new(b.x + 8.0 * d, b.cy() - ic / 2.0, ic, ic), icone, col.accent);
        // Le nom du mode seulement s'il tient en entier (sinon l'icône seule)
        let x = b.x + 8.0 * d + ic + 6.0 * d;
        if x + cx.measure(nom, 14.0) <= p.titre.right() {
            cx.text_at(x, b.cy(), nom, 14.0, col.accent);
        }
        cx.clip(None);
        if p.etiquette.w >= 1.0 {
            cx.clip(Some(p.etiquette));
            cx.text_at(p.etiquette.x + 8.0 * d, b.cy(), etiquette, 13.5, col.texte);
            cx.clip(None);
        }
    }

    /// La poignée : un point, et un tiret le long de chaque bord qu'elle déplace.
    fn dessiner_poignee(cx: &mut Cx, p: &Placee, (px, pl): (bool, bool), appuyee: bool) {
        let (d, col) = (cx.dp, cx.couleurs());
        let b = p.barre;
        let poignee = Rect::new((b.x + b.w - b.h).max(b.x), b.y, b.h.min(b.w), b.h);
        let couleur = if appuyee {
            col.accent
        } else if px || pl {
            col.texte
        } else {
            let [r, g, b, _] = col.pale;
            [r, g, b, 110]
        };
        let (q, t) = (poignee.inset(b.h * 0.22), 2.0 * d);
        let rd = 2.6 * d;
        cx.dl.rrect(Rect::new(q.cx() - rd, q.cy() - rd, 2.0 * rd, 2.0 * rd), rd, couleur);
        if px {
            cx.dl.line([q.x + q.w, q.y], [q.x + q.w, q.y + q.h], t, couleur);
        }
        if pl {
            cx.dl.line([q.x, q.y + q.h], [q.x + q.w, q.y + q.h], t, couleur);
        }
    }

    /// Dispose les cellules dans `r`, dessine leurs barres et suit les gestes. `modes` :
    /// le nom et l'icône de chaque mode ; `etiquette` : le texte de l'étiquette de
    /// chaque cellule ; `active` : la cellule marquée d'un trait d'accent. À appeler
    /// avant le contenu.
    /// `etat(mode)` : les cellules de ce mode ont une icône dans la zone d'état de
    /// leur barre.
    pub fn frame(&mut self, cx: &mut Cx, r: Rect, modes: &[(&str, Icon)], etiquette: &dyn Fn(CelluleId) -> String, active: Option<CelluleId>, etat: &dyn Fn(u32) -> bool) -> Vec<Placee> {
        let (d, col) = (cx.dp, cx.couleurs());
        let fil = d.max(1.0);
        let hb = (BARRE * cx.commande()).round();
        self.rect = r;
        let nom_de = |mode: u32| modes.get(mode as usize).copied().unwrap_or(("?", Icon::Help));
        let cadres = self.disposer(r);
        let plusieurs = cadres.len() > 1;
        self.placees.clear();
        let mut tire = false;
        for (id, mode, c) in cadres {
            let k = id as usize;
            let (nom, icone) = nom_de(mode);
            let e = etiquette(id);
            let p = Surface::placer(cx, id, mode, c, nom, &e, etat(mode));
            self.placees.push(p);
            self.dessiner_barre(cx, &p, nom, icone, &e, plusieurs && active == Some(id));
            let b = p.barre;
            let poignee = Rect::new((b.x + b.w - b.h).max(b.x), b.y, b.h.min(b.w), b.h);
            // La poignée déplace les bords qu'elle a en prise
            let (px, pl) = self.racine.prises(id).unwrap_or((false, false));
            let pk = sub_id(POIGNEE_ID, k);
            if px || pl {
                if let Some(g) = cx.ui.drag(pk, poignee) {
                    let (_, ox, oy) = *self.tirage.get_or_insert((id, c.x + c.w - g.x, c.y + c.h - g.y));
                    if g.moved && self.tirage.is_some_and(|t| t.0 == id) {
                        tire = true;
                        let (x, y) = (if px { g.x + ox } else { 0.0 }, if pl { g.y + oy } else { 0.0 });
                        self.racine.tirer(r, id, x, y, hb + 16.0 * d, &mut (!px, !pl));
                    }
                }
            }
            Surface::dessiner_poignee(cx, &p, (px, pl), cx.ui.pressed(pk));
            // La séparation à droite, sauf au bord de la surface
            if c.x + c.w < r.x + r.w - 0.5 {
                cx.dl.rrect(Rect::new(c.x + c.w - fil, c.y, fil, c.h), 0.0, col.ligne);
            }
        }
        if !tire && !self.placees.iter().any(|p| cx.ui.pressed(sub_id(POIGNEE_ID, p.id as usize))) {
            self.tirage = None;
        }
        self.placees.clone()
    }

    /// Le menu ouvert, par-dessus le contenu des cellules. `liste` : les lignes du menu
    /// de l'étiquette ; `actuel` : celle de chaque cellule. Renvoie le choix fait dans
    /// le menu de l'étiquette ; les choix du menu du mode passent par `changements`.
    ///
    /// `liste` : le nom de chaque verse, et s'il peut être supprimé (corbeille en
    /// bout de ligne). `perte(f)` : le verse que la cellule `f` ferait disparaître
    /// en le quittant ou en se fermant, s'il faut le confirmer.
    pub fn dessus(&mut self, cx: &mut Cx, modes: &[(&str, Icon)], liste: &[(String, bool)], actuel: &dyn Fn(CelluleId) -> Option<usize>, perte: &dyn Fn(CelluleId) -> Option<String>) -> Option<(CelluleId, Choix)> {
        let Some((p, quoi)) = self.menu.and_then(|(f, q)| self.placees.iter().find(|p| p.id == f).map(|p| (*p, q))) else {
            self.menu = None;
            self.menu_defile = (None, 0.0);
            self.confirmer = None;
            return None;
        };
        // Toucher hors du menu le referme
        if cx.ui.click(FOND_MENU, self.rect, None) {
            self.menu = None;
            self.confirmer = None;
            return None;
        }
        // La confirmation d'une suppression : la question, puis Supprimer / Annuler
        if let Some((attente, texte)) = self.confirmer.clone() {
            let fixes = [Some(("Supprimer", Icon::Corbeille)), Some(("Annuler", Icon::Close))];
            return match self.menu_liste(cx, &p, quoi == Menu::Etiquette, &[(texte, None)], &[], None, &fixes) {
                Some(Clic::Action(0)) => {
                    self.menu = None;
                    self.confirmer = None;
                    match attente {
                        Some(choix) => Some((p.id, choix)),
                        None => {
                            self.fermer(p.id);
                            None
                        }
                    }
                }
                Some(Clic::Action(_)) => {
                    self.confirmer = None;
                    None
                }
                _ => None,
            };
        }
        match quoi {
            Menu::Mode => {
                let elements: Vec<(String, Option<Icon>)> = modes.iter().map(|(n, i)| (n.to_string(), Some(*i))).collect();
                let mut fixes = vec![None];
                if self.nombre() > 1 {
                    fixes.push(Some(("Fermer la cellule", Icon::Close)));
                }
                match self.menu_liste(cx, &p, false, &elements, &[], Some(p.mode as usize), &fixes) {
                    Some(Clic::Element(i)) => {
                        self.menu = None;
                        if i as u32 != p.mode {
                            self.changer_mode(p.id, i as u32);
                        }
                    }
                    Some(Clic::Partage(sens)) => {
                        self.menu = None;
                        self.partager(p.id, sens);
                    }
                    Some(Clic::Action(_)) => {
                        // Fermer la dernière cellule d'un verse le supprime
                        if let Some(nom) = perte(p.id) {
                            self.confirmer = Some((None, format!("Fermer et supprimer « {nom} » ?")));
                        } else {
                            self.menu = None;
                            self.fermer(p.id);
                        }
                    }
                    _ => {}
                }
                None
            }
            Menu::Etiquette => {
                let elements: Vec<(String, Option<Icon>)> = liste.iter().map(|(n, _)| (n.clone(), None)).collect();
                let corbeilles: Vec<bool> = liste.iter().map(|x| x.1).collect();
                let ici = actuel(p.id);
                let choix = match self.menu_liste(cx, &p, true, &elements, &corbeilles, ici, &[Some(("Nouveau verse", Icon::Plus))]) {
                    Some(Clic::Element(i)) if Some(i) == ici => {
                        self.menu = None;
                        return None;
                    }
                    Some(Clic::Element(i)) => Choix::Element(i),
                    Some(Clic::Action(_)) => Choix::Nouveau,
                    Some(Clic::Corbeille(i)) => {
                        let nom = liste.get(i).map_or(String::new(), |x| x.0.clone());
                        self.confirmer = Some((Some(Choix::Supprimer(i)), format!("Supprimer « {nom} » ?")));
                        return None;
                    }
                    _ => return None,
                };
                // Quitter un verse que nulle autre cellule ne montre le supprime
                if let Some(nom) = perte(p.id) {
                    self.confirmer = Some((Some(choix), format!("Quitter et supprimer « {nom} » ?")));
                    return None;
                }
                self.menu = None;
                Some((p.id, choix))
            }
        }
    }

    /// Dessine un menu au-dessus de la barre de `p` : à gauche, sous le titre, ou à
    /// droite, sous l'étiquette. La liste des `elements` défile si la place manque ;
    /// les lignes `fixes` restent en bas (`None` : la ligne des deux partages).
    /// Une corbeille au bout des lignes `i` où `corbeilles[i]`.
    #[allow(clippy::too_many_arguments)]
    fn menu_liste(&mut self, cx: &mut Cx, p: &Placee, a_droite: bool, elements: &[(String, Option<Icon>)], corbeilles: &[bool], actuel: Option<usize>, fixes: &[Option<(&str, Icon)>]) -> Option<Clic> {
        let (d, col) = (cx.dp, cx.couleurs());
        let ouverture = self.menu;
        let lignes = elements.len() + fixes.len();
        let lh = (MENU_LIGNE * cx.commande()).round();
        // Assez large pour la plus longue ligne, dans la limite de l'espace
        let ic = (lh * 0.5).round();
        let mut w = MENU_LARGE * d * cx.theme.texte;
        for (i, (nom, icone)) in elements.iter().enumerate() {
            let marge = if icone.is_some() { 18.0 * d + ic } else { 12.0 * d };
            let corbeille = if corbeilles.get(i) == Some(&true) { lh } else { 12.0 * d };
            w = w.max(8.0 * d + marge + cx.mesure(nom, 15.0) + corbeille);
        }
        for (nom, _) in fixes.iter().flatten() {
            w = w.max(8.0 * d + 18.0 * d + ic + cx.mesure(nom, 15.0) + 12.0 * d);
        }
        let w = w.ceil().min(self.rect.w);
        let place = (p.barre.y - 2.0 * d - self.rect.y).max(lh * 2.0);
        let h = (lh * lignes as f32 + 8.0 * d).min(place);
        let x = if a_droite { p.etiquette.x + p.etiquette.w - 4.0 * d - w } else { p.titre.x + 4.0 * d };
        let x = x.min(self.rect.x + self.rect.w - w).max(self.rect.x);
        let y = (p.barre.y - h - 2.0 * d).max(self.rect.y);
        let m = Rect::new(x, y, w, h);
        cx.ui.region_add(id("surface/menu-fond"), m, Sense::Sink);
        let liste = Rect::new(m.x, m.y + 4.0 * d, m.w, (m.h - 8.0 * d - fixes.len() as f32 * lh).max(0.0));
        let contenu = elements.len() as f32 * lh;
        if self.menu_defile.0 != ouverture {
            // À l'ouverture, la ligne actuelle en vue
            let cible = (actuel.unwrap_or(0) as f32 + 1.0) * lh - liste.h;
            self.menu_defile = (ouverture, cible.max(0.0));
        }
        let mut off = self.menu_defile.1;
        let defilante = contenu > liste.h;
        if defilante {
            cx.ui.region_add(DEFILE_ID, liste, Sense::Scroll);
            off -= cx.ui.take_scroll(DEFILE_ID);
        }
        off = off.clamp(0.0, (contenu - liste.h).max(0.0));
        self.menu_defile.1 = off;
        cx.dl.shadow(Rect::new(m.x, m.y + 2.0 * d, m.w, m.h), 10.0 * d, 10.0 * d, col.ombre);
        cx.dl.rrect(m, 10.0 * d, col.surface);
        let mut clic = None;
        for (i, (nom, icone)) in elements.iter().enumerate() {
            let l = Rect::new(m.x + 4.0 * d, liste.y + i as f32 * lh - off, m.w - 8.0 * d, lh);
            if l.y + l.h <= liste.y || l.y >= liste.y + liste.h {
                continue;
            }
            cx.clip(Some(liste));
            let k = sub_id(LIGNE_MENU, i);
            if cx.ui.click(k, l, if defilante { Some(DEFILE_ID) } else { None }) {
                clic = Some(Clic::Element(i));
            }
            if cx.ui.pressed(k) {
                cx.dl.rrect(l, 8.0 * d, col.puce);
            }
            let est = actuel == Some(i);
            let mut tx = l.x + 12.0 * d;
            if let Some(icone) = icone {
                cx.icon(Rect::new(l.x + 10.0 * d, l.cy() - ic / 2.0, ic, ic), *icone, if est { col.accent } else { col.pale });
                tx = l.x + 18.0 * d + ic;
            }
            cx.text_at(tx, l.cy(), nom, 15.0, if est { col.accent } else { col.texte });
            if corbeilles.get(i) == Some(&true) {
                let c = Rect::new(l.right() - lh, l.y, lh, lh);
                let ck = sub_id(CORBEILLE_ID, i);
                if cx.ui.click(ck, c, if defilante { Some(DEFILE_ID) } else { None }) {
                    clic = Some(Clic::Corbeille(i));
                }
                if cx.ui.pressed(ck) {
                    cx.dl.rrect(c.inset(4.0 * d), 8.0 * d, col.puce);
                }
                cx.icon(Rect::new(c.cx() - ic / 2.0, c.cy() - ic / 2.0, ic, ic), Icon::Corbeille, col.pale);
            }
            cx.clip(None);
        }
        for (j, fixe) in fixes.iter().enumerate() {
            let l = Rect::new(m.x + 4.0 * d, liste.y + liste.h + j as f32 * lh, m.w - 8.0 * d, lh);
            cx.dl.rrect(Rect::new(l.x + 8.0 * d, l.y, l.w - 16.0 * d, d.max(1.0)), 0.0, col.ligne);
            match fixe {
                None => {
                    // Deux moitiés : côte à côte, et l'une sur l'autre
                    for (k, (sens, icone)) in [(Sens::Colonnes, Icon::ScinderColonnes), (Sens::Lignes, Icon::ScinderLignes)].into_iter().enumerate() {
                        let moitie = Rect::new(l.x + k as f32 * l.w / 2.0, l.y, l.w / 2.0, l.h).inset(2.0 * d);
                        let mk = sub_id(PARTAGE_ID, k);
                        if cx.ui.click(mk, moitie, None) {
                            clic = Some(Clic::Partage(sens));
                        }
                        if cx.ui.pressed(mk) {
                            cx.dl.rrect(moitie, 8.0 * d, col.puce);
                        }
                        cx.icon(Rect::new(moitie.cx() - ic / 2.0, l.cy() - ic / 2.0, ic, ic), icone, col.texte);
                    }
                }
                Some((nom, icone)) => {
                    let k = sub_id(LIGNE_MENU, 10_000 + j);
                    if cx.ui.click(k, l, None) {
                        clic = Some(Clic::Action(j));
                    }
                    if cx.ui.pressed(k) {
                        cx.dl.rrect(l, 8.0 * d, col.puce);
                    }
                    cx.icon(Rect::new(l.x + 10.0 * d, l.cy() - ic / 2.0, ic, ic).inset(ic * 0.1), *icone, col.pale);
                    cx.text_at(l.x + 18.0 * d + ic, l.cy(), nom, 15.0, col.pale);
                }
            }
        }
        // La barre de défilement
        if defilante && liste.h > 0.0 {
            let bh = (liste.h * liste.h / contenu).max(24.0 * d);
            let by = liste.y + off / (contenu - liste.h) * (liste.h - bh);
            cx.dl.rrect(Rect::new(m.x + m.w - 5.0 * d, by, 3.0 * d, bh), 1.5 * d, [0x6C, 0x6C, 0x80, 120]);
        }
        clic
    }

    /// Ouvre ou referme un menu, pour le pilote : celui du mode, ou de l'étiquette.
    pub fn ouvrir_menu(&mut self, f: CelluleId, etiquette: bool) {
        self.menu = Some((f, if etiquette { Menu::Etiquette } else { Menu::Mode }));
        self.confirmer = None;
    }

    /// Referme le menu ouvert, pour le pilote.
    pub fn fermer_menu(&mut self) {
        self.menu = None;
        self.confirmer = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partager_puis_fermer_rend_la_place() {
        let mut s = Surface::new(0);
        let n = s.partager(1, Sens::Colonnes).unwrap();
        assert_eq!(s.nombre(), 2);
        assert_eq!(s.mode(n), Some(0));
        assert_eq!(s.ecrire(), "colonnes 0.5000(C1:0, C2:0)");
        let relue = Surface::lire_avec(&s.ecrire(), &|t| t.parse().ok()).unwrap();
        assert_eq!(relue.racine, s.racine);
        assert!(s.fermer(1));
        assert_eq!(s.ecrire(), "C2:0");
        assert!(!s.fermer(2));
    }
}
