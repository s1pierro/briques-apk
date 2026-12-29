//! Composants tactiles : pastilles, pilules, onglets, interrupteurs, curseurs,
//! listes défilantes. Mode immédiat : chaque image redécrit l'interface.

use crate::draw::{Color, DrawList, Rect};
use crate::text::Text;
use crate::ui::{sub_id, Id, Sense, Ui};
use std::collections::HashMap;

/// Les couleurs de l'interface, tirées du thème.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Couleurs {
    pub fond: Color,
    pub surface: Color,
    pub texte: Color,
    pub pale: Color,
    pub accent: Color,
    /// Le texte et les icônes posés sur l'accent.
    pub sur_accent: Color,
    pub puce: Color,
    pub ligne: Color,
    pub ombre: Color,
}

/// Les accents proposés : nom, teinte sur fond clair, teinte sur fond sombre.
pub const ACCENTS: [(&str, Color, Color); 6] = [
    ("Indigo", [0x2A, 0x22, 0xD8, 255], [0x8B, 0x85, 0xFF, 255]),
    ("Bleu", [0x1D, 0x6F, 0xE0, 255], [0x5A, 0xA2, 0xFF, 255]),
    ("Turquoise", [0x0F, 0x76, 0x6E, 255], [0x2D, 0xD4, 0xBF, 255]),
    ("Vert", [0x15, 0x80, 0x3D, 255], [0x4A, 0xDE, 0x80, 255]),
    ("Orange", [0xC2, 0x41, 0x0C, 255], [0xFB, 0x92, 0x3C, 255]),
    ("Rose", [0xBE, 0x18, 0x5D, 255], [0xF4, 0x72, 0xB6, 255]),
];

/// L'apparence, réglable : la taille des commandes (pastilles, pilules, boutons,
/// onglets) et des lignes de liste en dp, l'échelle du texte, l'arrondi (0 : coins
/// presque droits, 1 : bouts ronds), l'accent et le thème sombre. `marge` : l'écart
/// autour des commandes, en dp ; à 0, l'affichage est aplati (commandes jointives,
/// sans ombre). `padding` : l'espace entre le bord d'une commande et son contenu, en
/// dp, jamais nul.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub commande: f32,
    pub ligne: f32,
    pub texte: f32,
    pub arrondi: f32,
    pub accent: usize,
    pub sombre: bool,
    pub marge: f32,
    pub padding: f32,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme { commande: 48.0, ligne: 48.0, texte: 1.0, arrondi: 1.0, accent: 0, sombre: false, marge: 10.0, padding: 16.0 }
    }
}

impl Theme {
    pub fn couleurs(&self) -> Couleurs {
        let (_, clair, fonce) = ACCENTS[self.accent.min(ACCENTS.len() - 1)];
        if self.sombre {
            Couleurs {
                fond: [0x14, 0x14, 0x1C, 255],
                surface: [0x1E, 0x1E, 0x2A, 255],
                texte: [0xEC, 0xEC, 0xF4, 255],
                pale: [0x9A, 0x9A, 0xB0, 255],
                accent: fonce,
                sur_accent: [0x14, 0x14, 0x1C, 255],
                puce: [0x2C, 0x2C, 0x3A, 255],
                ligne: [0x34, 0x34, 0x46, 255],
                ombre: [0, 0, 0, 110],
            }
        } else {
            Couleurs {
                fond: [0xF3, 0xF2, 0xFA, 255],
                surface: [255, 255, 255, 255],
                texte: [0x1B, 0x1B, 0x24, 255],
                pale: [0x6C, 0x6C, 0x80, 255],
                accent: clair,
                sur_accent: [255, 255, 255, 255],
                puce: [0xEF, 0xEE, 0xF6, 255],
                ligne: [0xE3, 0xE2, 0xEC, 255],
                ombre: [0x1B, 0x1B, 0x40, 60],
            }
        }
    }

    /// Le rayon des coins d'une commande de hauteur `h`.
    pub fn rayon(&self, h: f32) -> f32 {
        h / 2.0 * (0.12 + 0.88 * self.arrondi.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    List,
    Sliders,
    /// Le panneau Aspects (dev-rust/icons/tabler--palette.svg).
    Palette,
    /// Le mode Procédures (dev-rust/icons/tabler--script.svg).
    Script,
    /// Le mode Aperçu d'une procédure (dev-rust/icons/tabler--eye.svg).
    Oeil,
    /// Le panneau Profils et le mode Profil (dev-rust/icons/s1p--profil.svg).
    Profil,
    Reseau,
    /// Le mode Maillage (5.10, dev-rust/icons/s1p--maillage.svg) : un triangle
    /// partagé en quatre.
    Maillage,
    Help,
    Close,
    /// Trois points : le menu d'une fenêtre.
    Menu,
    Plus,
    /// Les touches spéciales du clavier : majuscule, effacer, entrée, baisser le clavier.
    Maj,
    Effacer,
    Entree,
    Baisser,
    /// Une batterie remplie à `niveau` (0 à 100) ; en charge, un éclair.
    Batterie { niveau: u8, charge: bool },
    /// Les fichiers : un dossier, un fichier ; une flèche vers le dossier parent.
    Dossier,
    Fichier,
    Haut,
    /// Un cube en perspective : la vue 3D.
    Cube,
    /// Partager une cellule : côte à côte, l'une sur l'autre.
    ScinderColonnes,
    ScinderLignes,
    /// Quatre coins d'un cadre : recadrer la vue.
    Cadrer,
    /// L'outil de métrologie des vues 3D (dev-rust/icons/iconoir--select-face-3d.svg ;
    /// la face pleine devient des hachures).
    Metrologie,
    /// Une corbeille : supprimer.
    Corbeille,
    /// Lu du cache des rendus (dev-rust/icons/tdesign--folder-import.svg).
    Cache,
    /// Retourner une brique sur sa jonction (dev-rust/icons/s1p--retourner.svg).
    Retourner,
    /// Le mode Graphe (dev-rust/icons/s1p--graphe.svg).
    Graphe,
    /// Le mode Recette (dev-rust/icons/s1p--recette.svg) et ses signes : la
    /// couronne de la racine, ajouter, retirer, garder l'intersection, déplacer,
    /// tourner, mettre à l'échelle, répéter (dev-rust/icons/s1p--*.svg).
    Recette,
    Couronne,
    Copier,
    /// Une flèche qui descend vers la gauche, vers ce qu'elle désigne.
    FlecheVers,
    /// Une flèche vers la droite (7.00 : exporter une chose).
    FlecheDroite,
    /// Une sphère, son équateur et un méridien : la caméra en trackball (7.10).
    Trackball,
    ChoseLibre,
    SignePlus,
    SigneMoins,
    SigneEt,
    /// Le OU exclusif : deux barres.
    SigneOu,
    Deplacer,
    Tourner,
    Echelle,
    Repeter,
    /// Le mode Modeleur (dev-rust/icons/iconoir--cube-cut-with-curve.svg).
    Modeleur,
    /// Le mode Étapes (dev-rust/icons/s1p--etapes.svg).
    Etapes,
    /// Le mode Slots (dev-rust/icons/iconoir--box-3d-point.svg).
    Slots,
    /// Le mode Liste des slots (dev-rust/icons/s1p--liste-slots.svg).
    ListeSlots,
    /// Les panneaux Briques, Méca et Constructions (dev-rust/icons/s1p--brique.svg,
    /// s1p--meca.svg, s1p--constructions.svg).
    Brique,
    Meca,
    Constructions,
    /// Le mode Assembleur (dev-rust/icons/s1p--assembleur.svg).
    Assembleur,
    /// Un interrupteur à trois positions : bouton à gauche (0), au milieu (1), à
    /// droite (2).
    Interrupteur(u8),
    /// Enregistrer une copie de travail (dev-rust/icons/s1p--disquette.svg).
    Disquette,
    /// Abandonner les modifications (dev-rust/icons/s1p--abandonner.svg).
    Abandonner,
    /// Les genres de liaison et de degré de liberté (4.90,
    /// dev-rust/icons/s1p--ddl-*.svg) : deux épaisseurs de trait, fin pour ce qui
    /// bouge, épais pour ce qui porte.
    DdlPivot,
    DdlPivotGlissant,
    DdlGlissiere,
    DdlRotule,
    /// Un cardan (7.20) : le croisillon et ses deux chapes.
    DdlCardan,
    DdlSoudure,
}

/// Défilement de chaque zone : position et hauteur du contenu.
pub type Scrolls = HashMap<Id, (f32, f32)>;

pub struct Cx<'a> {
    pub ui: &'a mut Ui,
    pub text: &'a mut Text,
    pub dl: &'a mut DrawList,
    pub dp: f32,
    pub theme: Theme,
}

/// Une ligne d'arbre pour `Cx::ligne_arbre`.
#[derive(Clone, Debug, Default)]
pub struct LigneArbre {
    /// La profondeur (0 : la racine).
    pub niveau: usize,
    /// Pour chaque ancêtre sous la racine : si son trait continue plus bas.
    pub guides: Vec<bool>,
    /// Le dernier enfant de son parent.
    pub dernier: bool,
    /// Des enfants listés dessous.
    pub enfants: bool,
    pub role: String,
    pub nom: String,
    pub resume: String,
    pub defaut: bool,
    pub choisie: bool,
    pub details: Vec<(String, bool)>,
}

/// Colonne de composants dans une zone défilante.
pub struct Body {
    pub x: f32,
    pub w: f32,
    pub y: f32,
    top: f32,
    id: Id,
    rect: Rect,
}

impl Body {
    /// L'identifiant de la zone défilante, pour qu'un glissement parti d'un composant
    /// la fasse défiler.
    pub fn id(&self) -> Id {
        self.id
    }

    /// Le rectangle visible de la zone.
    pub fn rect(&self) -> Rect {
        self.rect
    }
}

impl Cx<'_> {
    pub fn couleurs(&self) -> Couleurs {
        self.theme.couleurs()
    }

    /// La hauteur des commandes, en pixels.
    pub fn commande(&self) -> f32 {
        (self.theme.commande * self.dp).round()
    }

    /// L'écart entre deux commandes voisines, en pixels.
    pub fn ecart(&self) -> f32 {
        (self.theme.marge * self.dp).round()
    }

    /// La marge entre le bord d'une zone et les commandes posées dans son coin.
    pub fn coin(&self) -> f32 {
        (self.theme.marge * 1.4 * self.dp).round()
    }

    /// L'espace entre le bord d'une commande et son contenu, en pixels.
    pub fn pad(&self) -> f32 {
        (self.theme.padding.max(1.0) * self.dp).round()
    }

    /// L'ombre d'une commande, sauf en affichage aplati (marge nulle).
    pub fn ombre(&mut self, r: Rect, rayon: f32, flou: f32) {
        if self.theme.marge >= 1.0 {
            let c = self.couleurs().ombre;
            self.dl.shadow(Rect::new(r.x, r.y + 2.0 * self.dp, r.w, r.h), rayon, flou * self.dp, c);
        }
    }

    /// Une taille de texte (dp) en pixels, à l'échelle du thème.
    pub fn px(&self, size: f32) -> f32 {
        (size * self.theme.texte * self.dp).round()
    }

    pub fn measure(&mut self, s: &str, size: f32) -> f32 {
        let px = self.px(size);
        self.text.measure(s, px)
    }

    /// `s` tel quel s'il tient dans la largeur `w`, sinon raccourci d'un « … ».
    pub fn raccourcir(&mut self, s: &str, size: f32, w: f32) -> String {
        if self.measure(s, size) <= w {
            return s.to_string();
        }
        let mut c: Vec<char> = s.chars().collect();
        while c.pop().is_some() {
            let t = format!("{}…", c.iter().collect::<String>().trim_end());
            if self.measure(&t, size) <= w {
                return t;
            }
        }
        "…".into()
    }

    fn label(&mut self, x: f32, cy: f32, s: &str, size: f32, color: Color) {
        let px = self.px(size);
        let base = cy + self.text.center_offset(px);
        self.text.draw(self.dl, x, base, s, px, color);
    }

    pub fn text_at(&mut self, x: f32, cy: f32, s: &str, size: f32, color: Color) {
        self.label(x, cy, s, size, color);
    }

    /// Largeur d'un texte écrit par `text_at`.
    pub fn mesure(&mut self, s: &str, size: f32) -> f32 {
        let px = self.px(size);
        self.text.mesurer(s, px, false)
    }

    /// Texte en police à chasse fixe (lignes d'état), centré verticalement sur `cy`.
    /// Largeur d'un texte en chasse fixe.
    pub fn mesure_mono(&mut self, s: &str, size: f32) -> f32 {
        let px = self.px(size);
        self.text.mesurer(s, px, true)
    }

    pub fn mono_at(&mut self, x: f32, cy: f32, s: &str, size: f32, color: Color) {
        let px = self.px(size);
        let base = cy + self.text.center_offset(px);
        self.text.dessiner(self.dl, x, base, s, px, color, true);
    }

    /// Texte calé à droite sur `right`.
    pub fn text_right(&mut self, right: f32, cy: f32, s: &str, size: f32, color: Color) {
        let w = self.measure(s, size);
        self.label(right - w, cy, s, size, color);
    }

    pub fn centered(&mut self, r: Rect, s: &str, size: f32, color: Color) {
        let w = self.measure(s, size);
        self.label(r.cx() - w / 2.0, r.cy(), s, size, color);
    }

    pub fn clip(&mut self, c: Option<Rect>) {
        self.dl.set_clip(c);
        self.ui.set_clip(c);
    }

    pub fn icon(&mut self, r: Rect, icon: Icon, color: Color) {
        let (cx, cy, u) = (r.cx(), r.cy(), r.w.min(r.h) / 24.0);
        let t = 2.2 * u;
        let p = |x: f32, y: f32| [cx + x * u, cy + y * u];
        match icon {
            Icon::List => {
                for y in [-6.0, 0.0, 6.0] {
                    self.dl.rrect(Rect::new(cx - 8.5 * u - 1.3 * u, cy + (y - 1.3) * u, 2.6 * u, 2.6 * u), 1.3 * u, color);
                    self.dl.line(p(-4.0, y), p(9.0, y), t, color);
                }
            }
            Icon::Sliders => {
                for (y, k) in [(-6.0, 3.0), (0.0, -3.5), (6.0, 2.0)] {
                    self.dl.line(p(-9.0, y), p(9.0, y), 1.6 * u, color);
                    self.dl.rrect(Rect::new(cx + (k - 2.5) * u, cy + (y - 2.5) * u, 5.0 * u, 5.0 * u), 2.5 * u, color);
                }
            }
            Icon::Help => self.centered(r, "?", 0.85 * r.h / self.dp / self.theme.texte, color),
            Icon::Menu => {
                for y in [-6.5, 0.0, 6.5] {
                    self.dl.rrect(Rect::new(cx - 1.7 * u, cy + (y - 1.7) * u, 3.4 * u, 3.4 * u), 1.7 * u, color);
                }
            }
            Icon::Cube => {
                let (a, b) = (8.7, 5.0);
                let v = [p(0.0, -10.0), p(a, -b), p(a, b), p(0.0, 10.0), p(-a, b), p(-a, -b)];
                for i in 0..6 {
                    self.dl.line(v[i], v[(i + 1) % 6], 1.8 * u, color);
                }
                // Les arêtes vues depuis le coin le plus proche
                let o = p(0.0, 0.0);
                for k in [1, 3, 5] {
                    self.dl.line(o, v[k], 1.8 * u, color);
                }
            }
            Icon::ScinderColonnes | Icon::ScinderLignes => {
                let b = Rect::new(cx - 10.0 * u, cy - 8.0 * u, 20.0 * u, 16.0 * u);
                self.dl.rrect(b, 2.5 * u, color);
                self.dl.rrect(b.inset(1.8 * u), 1.2 * u, self.theme.couleurs().surface);
                if icon == Icon::ScinderColonnes {
                    self.dl.line(p(0.0, -8.0), p(0.0, 8.0), 1.8 * u, color);
                } else {
                    self.dl.line(p(-10.0, 0.0), p(10.0, 0.0), 1.8 * u, color);
                }
            }
            Icon::Cadrer => {
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let c = p(9.0 * sx, 8.0 * sy);
                    self.dl.line(c, p(9.0 * sx - 5.0 * sx, 8.0 * sy), 1.8 * u, color);
                    self.dl.line(c, p(9.0 * sx, 8.0 * sy - 5.0 * sy), 1.8 * u, color);
                }
                self.dl.rrect(Rect::new(cx - 2.0 * u, cy - 2.0 * u, 4.0 * u, 4.0 * u), 2.0 * u, color);
            }
            Icon::Maj => {
                let v = [p(0.0, -9.0), p(8.0, 0.0), p(4.0, 0.0), p(4.0, 8.0), p(-4.0, 8.0), p(-4.0, 0.0), p(-8.0, 0.0)];
                for i in 0..v.len() {
                    self.dl.line(v[i], v[(i + 1) % v.len()], 1.8 * u, color);
                }
            }
            Icon::Effacer => {
                let v = [p(-10.0, 0.0), p(-4.0, -7.0), p(9.0, -7.0), p(9.0, 7.0), p(-4.0, 7.0)];
                for i in 0..v.len() {
                    self.dl.line(v[i], v[(i + 1) % v.len()], 1.8 * u, color);
                }
                self.dl.line(p(-1.0, -3.0), p(5.0, 3.0), 1.8 * u, color);
                self.dl.line(p(5.0, -3.0), p(-1.0, 3.0), 1.8 * u, color);
            }
            Icon::Entree => {
                self.dl.line(p(8.0, -7.0), p(8.0, 2.0), t, color);
                self.dl.line(p(8.0, 2.0), p(-8.0, 2.0), t, color);
                self.dl.line(p(-8.0, 2.0), p(-3.5, -2.5), t, color);
                self.dl.line(p(-8.0, 2.0), p(-3.5, 6.5), t, color);
            }
            Icon::Baisser => {
                self.dl.line(p(-7.0, -3.0), p(0.0, 4.0), t, color);
                self.dl.line(p(0.0, 4.0), p(7.0, -3.0), t, color);
            }
            Icon::Batterie { niveau, charge } => {
                let (w, h, e) = (18.0 * u, 10.0 * u, 1.5 * u);
                let b = Rect::new(cx - w / 2.0 - u, cy - h / 2.0, w, h);
                self.dl.rrect(b, 2.0 * u, color);
                self.dl.rrect(b.inset(e), 1.0 * u, self.theme.couleurs().surface);
                let plein = b.inset(e + u);
                let f = (niveau.min(100) as f32 / 100.0) * plein.w;
                let teinte = if charge { self.theme.couleurs().accent } else if niveau <= 15 { [0xE0, 0x3A, 0x3A, 255] } else { color };
                self.dl.rrect(Rect::new(plein.x, plein.y, f, plein.h), 0.6 * u, teinte);
                self.dl.rrect(Rect::new(b.right(), cy - 2.5 * u, 2.0 * u, 5.0 * u), u, color);
                if charge {
                    let s = self.theme.couleurs().surface;
                    self.dl.line(p(1.0, -5.5), p(-2.0, 0.5), 2.2 * u, s);
                    self.dl.line(p(-2.0, 0.5), p(1.0, 0.5), 2.2 * u, s);
                    self.dl.line(p(1.0, 0.5), p(-2.0, 5.5), 2.2 * u, s);
                }
            }
            Icon::Corbeille => self.trace_svg(S1P_CORBEILLE, r, t, color),
            Icon::DdlPivot => {
                self.trace_svg(DDL_PIVOT_FIN, r, t, color);
                self.trace_svg(DDL_PIVOT_EPAIS, r, 2.0 * t, color);
            }
            Icon::DdlPivotGlissant => self.trace_svg(DDL_PIVOT_GLISSANT, r, t, color),
            Icon::DdlGlissiere => self.trace_svg(DDL_GLISSIERE, r, t, color),
            Icon::DdlRotule => {
                self.trace_svg(DDL_ROTULE_FIN, r, t, color);
                self.trace_svg(DDL_ROTULE_EPAIS, r, 2.0 * t, color);
            }
            Icon::DdlCardan => {
                self.trace_svg("M6 7.5C3.8 9.2 3.8 14.8 6 16.5 M18 7.5C20.2 9.2 20.2 14.8 18 16.5", r, t, color);
                self.trace_svg("M6 12H18 M12 6V18", r, 2.0 * t, color);
            }
            Icon::DdlSoudure => {
                self.trace_svg(DDL_SOUDURE_FIN, r, t, color);
                self.trace_svg(DDL_SOUDURE_EPAIS, r, 2.0 * t, color);
                // Le point de soudure, plein
                let d = 5.4 * u;
                self.dl.rrect(Rect::new(cx + 2.8 * u - d / 2.0, cy - d / 2.0, d, d), d / 2.0, color);
            }
            Icon::Disquette => self.trace_svg(S1P_DISQUETTE, r, t, color),
            Icon::Metrologie => self.trace_svg(ICONOIR_FACE_3D, r, t, color),
            Icon::Abandonner => self.trace_svg(S1P_ABANDONNER, r, t, color),
            Icon::Cache => self.trace_svg(TDESIGN_DOSSIER_IMPORT, r, t, color),
            Icon::Modeleur => self.trace_svg(ICONOIR_CUBE_COUPE, r, t, color),
            Icon::Etapes => self.trace_svg(S1P_ETAPES, r, t, color),
            Icon::Slots => self.trace_svg(ICONOIR_BOITE_POINT, r, t, color),
            Icon::ListeSlots => self.trace_svg(S1P_LISTE_SLOTS, r, t, color),
            Icon::Brique => self.trace_svg(S1P_BRIQUE, r, t, color),
            Icon::Palette => self.trace_svg(TABLER_PALETTE, r, t, color),
            Icon::Script => self.trace_svg(TABLER_SCRIPT, r, t, color),
            Icon::Oeil => self.trace_svg(TABLER_OEIL, r, t, color),
            Icon::Profil => self.trace_svg(S1P_PROFIL, r, t, color),
            Icon::Reseau => self.trace_svg(S1P_RESEAU, r, t, color),
            Icon::Maillage => self.trace_svg(S1P_MAILLAGE, r, t, color),
            Icon::Meca => self.trace_svg(S1P_MECA, r, t, color),
            Icon::Constructions => self.trace_svg(S1P_CONSTRUCTIONS, r, t, color),
            Icon::Assembleur => self.trace_svg(S1P_ASSEMBLEUR, r, t, color),
            Icon::Retourner => self.trace_svg(S1P_RETOURNER, r, t, color),
            Icon::Graphe => self.trace_svg(S1P_GRAPHE, r, t, color),
            Icon::Recette => self.trace_svg(S1P_RECETTE, r, t, color),
            Icon::Couronne => self.trace_svg(S1P_COURONNE, r, t, color),
            Icon::Copier => self.trace_svg(ICONOIR_COPIER, r, t, color),
            Icon::FlecheVers => self.trace_svg("M19 5L7 17 M7 9V17H15", r, t, color),
            Icon::FlecheDroite => self.trace_svg("M3 12H19 M13 6L19 12L13 18", r, t, color),
            Icon::Trackball => self.trace_svg("M21 12C21 16.97 16.97 21 12 21C7.03 21 3 16.97 3 12C3 7.03 7.03 3 12 3C16.97 3 21 7.03 21 12Z M21 12C21 13.93 16.97 15.5 12 15.5C7.03 15.5 3 13.93 3 12C3 10.07 7.03 8.5 12 8.5C16.97 8.5 21 10.07 21 12Z M12 3C13.93 3 15.5 7.03 15.5 12C15.5 16.97 13.93 21 12 21C10.07 21 8.5 16.97 8.5 12C8.5 7.03 10.07 3 12 3Z", r, t, color),
            Icon::ChoseLibre => self.trace_svg(S1P_CHOSE_LIBRE, r, t, color),
            Icon::SignePlus => self.trace_svg(S1P_PLUS, r, t, color),
            Icon::SigneMoins => self.trace_svg(S1P_MOINS, r, t, color),
            Icon::SigneEt => self.trace_svg(S1P_ET, r, t, color),
            Icon::SigneOu => self.trace_svg("M9 4.5V19.5 M15 4.5V19.5", r, t, color),
            Icon::Deplacer => self.trace_svg(S1P_DEPLACER, r, t, color),
            Icon::Tourner => self.trace_svg(S1P_TOURNER, r, t, color),
            Icon::Echelle => self.trace_svg(S1P_ECHELLE, r, t, color),
            Icon::Repeter => self.trace_svg(S1P_REPETER, r, t, color),
            Icon::Interrupteur(position) => {
                self.trace_svg(S1P_INTERRUPTEUR, r, t, color);
                let bouton = match position {
                    0 => S1P_BOUTON_GAUCHE,
                    1 => S1P_BOUTON_MILIEU,
                    _ => S1P_BOUTON_DROITE,
                };
                self.trace_svg(bouton, r, t, color);
            }
            Icon::Plus => {
                self.dl.line(p(-8.0, 0.0), p(8.0, 0.0), t, color);
                self.dl.line(p(0.0, -8.0), p(0.0, 8.0), t, color);
            }
            Icon::Dossier => {
                self.dl.rrect(Rect::new(cx - 10.0 * u, cy - 8.5 * u, 9.0 * u, 5.0 * u), 1.5 * u, color);
                self.dl.rrect(Rect::new(cx - 10.0 * u, cy - 5.5 * u, 20.0 * u, 14.0 * u), 2.0 * u, color);
            }
            Icon::Fichier => {
                let e = 1.8 * u;
                let v = [p(-6.5, -9.5), p(2.5, -9.5), p(7.0, -5.0), p(7.0, 9.5), p(-6.5, 9.5)];
                for i in 0..v.len() {
                    self.dl.line(v[i], v[(i + 1) % v.len()], e, color);
                }
                self.dl.line(p(2.5, -9.5), p(2.5, -5.0), e, color);
                self.dl.line(p(2.5, -5.0), p(7.0, -5.0), e, color);
            }
            Icon::Haut => {
                self.dl.line(p(0.0, 8.0), p(0.0, -8.0), t, color);
                self.dl.line(p(-6.5, -1.5), p(0.0, -8.0), t, color);
                self.dl.line(p(6.5, -1.5), p(0.0, -8.0), t, color);
            }
            Icon::Close => {
                self.dl.line(p(-6.0, -6.0), p(6.0, 6.0), t, color);
                self.dl.line(p(6.0, -6.0), p(-6.0, 6.0), t, color);
            }
        }
    }

    /// Trace un chemin SVG d'iconoir (commandes absolues M L H V C Z, repère 24 × 24)
    /// dans le carré `r`, en traits droits.
    fn trace_svg(&mut self, chemin: &str, r: Rect, t: f32, color: Color) {
        let u = r.w.min(r.h) / 24.0;
        let (x0, y0) = (r.cx() - 12.0 * u, r.cy() - 12.0 * u);
        let q = |x: f32, y: f32| [x0 + x * u, y0 + y * u];
        // Les jetons : lettres et nombres
        let mut jetons: Vec<Result<char, f32>> = Vec::new();
        let mut nombre = String::new();
        let fin = |n: &mut String, j: &mut Vec<Result<char, f32>>| {
            if !n.is_empty() {
                if let Ok(v) = n.parse() {
                    j.push(Err(v));
                }
                n.clear();
            }
        };
        for ch in chemin.chars() {
            match ch {
                'A'..='Z' | 'a'..='z' => {
                    fin(&mut nombre, &mut jetons);
                    jetons.push(Ok(ch));
                }
                '-' if !nombre.is_empty() && !nombre.ends_with('e') => {
                    fin(&mut nombre, &mut jetons);
                    nombre.push(ch);
                }
                '.' if nombre.contains('.') => {
                    fin(&mut nombre, &mut jetons);
                    nombre.push(ch);
                }
                '0'..='9' | '.' | '-' => nombre.push(ch),
                _ => fin(&mut nombre, &mut jetons),
            }
        }
        fin(&mut nombre, &mut jetons);
        let (mut i, mut cmd) = (0, 'M');
        let (mut cur, mut debut) = ([0.0f32; 2], [0.0f32; 2]);
        let lire = |i: &mut usize, n: usize| -> Option<Vec<f32>> {
            let v: Vec<f32> = jetons.get(*i..*i + n)?.iter().map(|j| j.err()).collect::<Option<Vec<f32>>>()?;
            *i += n;
            Some(v)
        };
        while i < jetons.len() {
            if let Ok(c) = jetons[i] {
                cmd = c;
                i += 1;
                if c == 'Z' || c == 'z' {
                    self.dl.line(q(cur[0], cur[1]), q(debut[0], debut[1]), t, color);
                    cur = debut;
                    continue;
                }
            }
            match cmd {
                'M' => {
                    let Some(v) = lire(&mut i, 2) else { break };
                    cur = [v[0], v[1]];
                    debut = cur;
                    cmd = 'L';
                }
                'L' => {
                    let Some(v) = lire(&mut i, 2) else { break };
                    self.dl.line(q(cur[0], cur[1]), q(v[0], v[1]), t, color);
                    cur = [v[0], v[1]];
                }
                'H' => {
                    let Some(v) = lire(&mut i, 1) else { break };
                    self.dl.line(q(cur[0], cur[1]), q(v[0], cur[1]), t, color);
                    cur[0] = v[0];
                }
                'V' => {
                    let Some(v) = lire(&mut i, 1) else { break };
                    self.dl.line(q(cur[0], cur[1]), q(cur[0], v[0]), t, color);
                    cur[1] = v[0];
                }
                'C' => {
                    let Some(v) = lire(&mut i, 6) else { break };
                    let mut a = cur;
                    for s in 1..=8 {
                        let s = s as f32 / 8.0;
                        let m = 1.0 - s;
                        let b = [0, 1].map(|k| m * m * m * cur[k] + 3.0 * m * m * s * v[k] + 3.0 * m * s * s * v[2 + k] + s * s * s * v[4 + k]);
                        self.dl.line(q(a[0], a[1]), q(b[0], b[1]), t, color);
                        a = b;
                    }
                    cur = [v[4], v[5]];
                }
                _ => break,
            }
        }
    }

    /// Bouton flottant à icône, carré de la taille des commandes, à partir de (x, y).
    pub fn pastille(&mut self, id: Id, x: f32, y: f32, icon: Icon, active: bool) -> bool {
        let h = self.commande();
        let r = Rect::new(x, y, h, h);
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, None);
        let pressed = self.ui.pressed(id);
        let rayon = self.theme.rayon(h);
        self.ombre(r, rayon, 8.0);
        let bg = if active { c.accent } else if pressed { c.puce } else { c.surface };
        self.dl.rrect(r, rayon, bg);
        let inset = (self.pad() * 0.6).min(r.w * 0.35);
        self.icon(r.inset(inset), icon, if active { c.sur_accent } else { c.accent });
        clicked
    }

    /// Pastille aplatie, pour une barre : carrée, sans marge ni ombre.
    pub fn pastille_plate(&mut self, id: Id, r: Rect, icon: Icon, active: bool) -> bool {
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, None);
        if active {
            self.dl.rrect(r, 0.0, c.accent);
        } else if self.ui.pressed(id) {
            self.dl.rrect(r, 0.0, c.puce);
        }
        let inset = (self.pad() * 0.6).min(r.w * 0.35);
        self.icon(r.inset(inset), icon, if active { c.sur_accent } else { c.accent });
        clicked
    }

    /// Icône seule, discrète : pâle, sans fond ni ombre, un fond pâle sous le doigt.
    pub fn icone_discrete(&mut self, id: Id, r: Rect, icon: Icon) -> bool {
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, None);
        if self.ui.pressed(id) {
            let rayon = self.theme.rayon(r.h);
            self.dl.rrect(r, rayon, c.puce);
        }
        self.icon(r.inset(r.w * 0.22), icon, c.pale);
        clicked
    }

    /// Le cadenas d'une cellule (dev-rust/icons/s1p--cadenas.svg et
    /// s1p--cadenas-ouvert.svg), dessiné à plat dans `r` : un corps plein, une anse
    /// épaisse (levée s'il est ouvert) et le trou de la serrure. Rouge fermé, pâle
    /// ouvert. Vrai au toucher.
    pub fn cadenas(&mut self, id: Id, r: Rect, ferme: bool) -> bool {
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, None);
        if self.ui.pressed(id) {
            let rayon = self.theme.rayon(r.h);
            self.dl.rrect(r, rayon, c.puce);
        }
        let rouge: Color = [0xD0, 0x3A, 0x3A, 255];
        let col = if ferme { rouge } else { c.pale };
        // Dans une boîte de 24 unités, comme les icônes
        let i = r.inset(r.w * 0.2);
        let u = i.w.min(i.h) / 24.0;
        let (x0, y0) = (i.cx() - 12.0 * u, i.cy() - 12.0 * u);
        let q = |x: f32, y: f32| [x0 + x * u, y0 + y * u];
        let rect = |x: f32, y: f32, w: f32, h: f32| Rect::new(x0 + x * u, y0 + y * u, w * u, h * u);
        // L'anse : un demi-anneau et ses deux jambes, levée de 3 unités ouverte, sa
        // jambe droite alors courte
        let leve = if ferme { 0.0 } else { 3.0 };
        let (r0, r1) = (3.4, 5.6);
        self.dl.secteur(q(12.0, 8.0 - leve), r0 * u, r1 * u, std::f32::consts::PI, std::f32::consts::TAU, 0.0, col);
        self.dl.rrect(rect(12.0 - r1, 8.0 - leve, r1 - r0, 4.0 + leve), 0.0, col);
        let droite = if ferme { 4.0 } else { 1.2 };
        self.dl.rrect(rect(12.0 + r0, 8.0 - leve, r1 - r0, droite), 0.0, col);
        // Le corps, et le trou de la serrure dans la couleur du fond
        self.dl.rrect(rect(4.0, 11.0, 16.0, 11.0), 2.2 * u, col);
        self.dl.rrect(rect(10.6, 14.0, 2.8, 2.8), 1.4 * u, c.surface);
        self.dl.rrect(rect(11.3, 15.5, 1.4, 3.6), 0.7 * u, c.surface);
        clicked
    }

    /// Pilule flottante, à la taille des commandes, à partir de (x, y).
    pub fn pill(&mut self, id: Id, x: f32, y: f32, label: &str, active: bool) -> bool {
        let r = Rect::new(x, y, self.pill_width(label), self.commande());
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, None);
        let pressed = self.ui.pressed(id);
        let rayon = self.theme.rayon(r.h);
        self.ombre(r, rayon, 6.0);
        self.dl.rrect(r, rayon, if active { c.accent } else if pressed { c.puce } else { c.surface });
        self.centered(r, label, 15.0, if active { c.sur_accent } else { c.texte });
        clicked
    }

    pub fn pill_width(&mut self, label: &str) -> f32 {
        self.measure(label, 15.0) + 2.0 * self.pad()
    }

    /// Rangée d'onglets, à la taille des commandes, à partir de (x, y). Renvoie
    /// l'onglet choisi.
    pub fn tabs(&mut self, id: Id, x: f32, y: f32, labels: &[&str], selected: usize) -> usize {
        let (mut x, mut result) = (x, selected);
        let (h, c) = (self.commande(), self.couleurs());
        for (i, label) in labels.iter().enumerate() {
            let w = self.measure(label, 15.0) + 2.0 * self.pad();
            let t = Rect::new(x, y, w, h);
            if self.ui.click(sub_id(id, i), t, None) {
                result = i;
            }
            let on = i == selected;
            self.dl.rrect(t, self.theme.rayon(h), if on { c.accent } else { c.puce });
            self.centered(t, label, 15.0, if on { c.sur_accent } else { c.texte });
            x += w + (self.theme.marge * 0.6 * self.dp).round();
        }
        result
    }

    pub fn body(&mut self, id: Id, rect: Rect, scrolls: &Scrolls) -> Body {
        self.ui.region_add(id, rect, Sense::Scroll);
        let delta = self.ui.take_scroll(id);
        let (off, content) = scrolls.get(&id).copied().unwrap_or((0.0, 0.0));
        let off = (off - delta).clamp(0.0, (content - rect.h).max(0.0));
        self.clip(Some(rect));
        let pad = 14.0 * self.dp;
        Body { x: rect.x + pad, w: rect.w - 2.0 * pad, y: rect.y + 8.0 * self.dp - off, top: rect.y - off, id, rect }
    }

    pub fn body_end(&mut self, b: Body, scrolls: &mut Scrolls) {
        self.clip(None);
        let content = b.y - b.top + 12.0 * self.dp;
        let off = b.rect.y - b.top;
        scrolls.insert(b.id, (off, content));
        if content > b.rect.h {
            let h = (b.rect.h * b.rect.h / content).max(32.0 * self.dp);
            let y = b.rect.y + off / (content - b.rect.h) * (b.rect.h - h);
            self.dl.rrect(Rect::new(b.rect.right() - 6.0 * self.dp, y, 3.0 * self.dp, h), 1.5 * self.dp, [0x6C, 0x6C, 0x80, 120]);
        }
    }

    pub fn section(&mut self, b: &mut Body, title: &str) {
        b.y += 10.0 * self.dp;
        let c = self.couleurs();
        self.label(b.x, b.y + 12.0 * self.dp * self.theme.texte, title, 12.5, c.pale);
        b.y += (10.0 + 18.0 * self.theme.texte) * self.dp;
    }

    pub fn paragraph(&mut self, b: &mut Body, s: &str) {
        let (px, c, k) = (self.px(15.0), self.couleurs(), self.theme.texte);
        for line in self.text.wrap(s, px, b.w) {
            self.label(b.x, b.y + 11.0 * self.dp * k, &line, 15.0, c.texte);
            b.y += 22.0 * self.dp * k;
        }
        b.y += 8.0 * self.dp;
    }

    /// Ligne de liste bord à bord. Renvoie vrai à l'appui.
    pub fn row(&mut self, b: &mut Body, id: Id, label: &str, swatch: Option<Color>, selected: bool) -> bool {
        self.ligne_liste(b, id, label, swatch, selected, 0.0)
    }

    /// Ligne de liste dont le libellé, raccourci s'il le faut, laisse `droite` libre
    /// au bout de la ligne.
    fn ligne_liste(&mut self, b: &mut Body, id: Id, label: &str, swatch: Option<Color>, selected: bool, droite: f32) -> bool {
        let r = Rect::new(b.rect.x, b.y, b.rect.w, (self.theme.ligne * self.dp).round());
        self.ligne_dans(b, r, id, label, swatch, selected, droite, (22.0, 16.0))
    }

    /// Une ligne de liste tenue dans la colonne courante de `b` (b.x, b.w), et non
    /// dans toute la largeur de la zone : pour une colonne parmi d'autres.
    pub fn ligne_colonne(&mut self, b: &mut Body, id: Id, label: &str, swatch: Option<Color>, selected: bool) -> bool {
        let r = Rect::new(b.x - 4.0 * self.dp, b.y, b.w + 4.0 * self.dp, (self.theme.ligne * self.dp).round());
        self.ligne_dans(b, r, id, label, swatch, selected, 0.0, (22.0, 16.0))
    }

    /// Hauteur d'une ligne serrée (les ateliers), en pixels.
    pub fn ligne_serree_h(&self) -> f32 {
        (self.theme.ligne * 0.7 * self.dp).round()
    }

    /// Une ligne de colonne serrée, pour un niveau sous une autre ligne (les
    /// ateliers) : moins haute, pastille et texte plus petits.
    pub fn ligne_serree(&mut self, b: &mut Body, id: Id, label: &str, swatch: Option<Color>, selected: bool) -> bool {
        let r = Rect::new(b.x - 4.0 * self.dp, b.y, b.w + 4.0 * self.dp, self.ligne_serree_h());
        self.ligne_dans(b, r, id, label, swatch, selected, 0.0, (18.0, 15.0))
    }

    #[allow(clippy::too_many_arguments)]
    fn ligne_dans(&mut self, b: &mut Body, r: Rect, id: Id, label: &str, swatch: Option<Color>, selected: bool, droite: f32, (pastille, taille): (f32, f32)) -> bool {
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, Some(b.id));
        if self.ui.pressed(id) || selected {
            self.dl.rrect(r.inset(2.0 * self.dp), self.theme.rayon(r.h) * 0.45, c.puce);
        }
        let mut x = b.x;
        if let Some(sw) = swatch {
            let s = pastille * self.dp;
            self.dl.rrect(Rect::new(x, r.cy() - s / 2.0, s, s), s * 0.27 * self.theme.arrondi.max(0.2), sw);
            x += s + 10.0 * self.dp;
        }
        let label = self.raccourcir(label, taille, b.x + b.w - droite - x);
        self.label(x, r.cy(), &label, taille, if selected { c.accent } else { c.texte });
        b.y += r.h;
        clicked
    }

    /// Ligne de liste avec, à droite, une indication pâle (un nombre, un état).
    /// Une ligne de liste à deux étages (2.10) : le nom sur toute la largeur, la
    /// légende dessous, plus petite et pâle ; aussi haute que les deux, pour un
    /// toucher aussi large qu'une ligne simple sans son vide. Vrai au toucher.
    pub fn ligne_double(&mut self, b: &mut Body, id: Id, titre: &str, swatch: Option<Color>, legende: &str, selected: bool) -> bool {
        let (rx, rw, tx, tw) = (b.rect.x, b.rect.w, b.x, b.w);
        self.ligne_double_dans(b, id, (rx, rw), (tx, tw), titre, swatch, legende, selected, true)
    }

    /// Une ligne double dans une colonne (4.80) : la zone touchable `zone` (x,
    /// largeur), le texte dans `texte` (x, largeur). Choisie, son fond ne se peint
    /// que si `fond` (une ligne encadrée n'en a pas besoin).
    #[allow(clippy::too_many_arguments)]
    pub fn ligne_double_dans(&mut self, b: &mut Body, id: Id, zone: (f32, f32), texte: (f32, f32), titre: &str, swatch: Option<Color>, legende: &str, selected: bool, fond: bool) -> bool {
        let (dp, c) = (self.dp, self.couleurs());
        let (t1, t2) = (16.0, 13.5);
        let (h1, h2) = (self.px(t1) * 1.15, if legende.is_empty() { 0.0 } else { self.px(t2) * 1.15 });
        let marge = 3.0 * dp;
        let r = Rect::new(zone.0, b.y, zone.1, (h1 + h2 + 2.0 * marge).round());
        let clicked = self.ui.click(id, r, Some(b.id));
        if self.ui.pressed(id) || (selected && fond) {
            self.dl.rrect(r.inset(2.0 * dp), self.theme.rayon(r.h) * 0.45, c.puce);
        }
        // La pastille, centrée sur les deux étages
        let mut x = texte.0;
        if let Some(sw) = swatch {
            let s = 22.0 * dp;
            self.dl.rrect(Rect::new(x, r.cy() - s / 2.0, s, s), s * 0.27 * self.theme.arrondi.max(0.2), sw);
            x += s + 10.0 * dp;
        }
        let w = texte.0 + texte.1 - x;
        let titre = self.raccourcir(titre, t1, w);
        self.label(x, r.y + marge + h1 / 2.0, &titre, t1, if selected { c.accent } else { c.texte });
        if !legende.is_empty() {
            let legende = self.raccourcir(legende, t2, w);
            self.label(x, r.y + marge + h1 + h2 / 2.0, &legende, t2, c.pale);
        }
        b.y += r.h;
        clicked
    }

    /// L'en-tête d'un atelier (2.30) : le nom de la copie de travail sur une
    /// ligne ; modifiée, le nom passe en accent, une disquette à gauche
    /// l'enregistre et une flèche de retour à droite abandonne. Rend Some(true)
    /// pour enregistrer, Some(false) pour abandonner.
    pub fn entete_copie(&mut self, b: &mut Body, id: Id, nom: &str, modifie: bool) -> Option<bool> {
        let (dp, c) = (self.dp, self.couleurs());
        let h = (self.commande() * 0.8).round();
        b.y += 4.0 * dp;
        let r = Rect::new(b.x, b.y, b.w, h);
        let mut x = r.x;
        let mut droite = r.right();
        let mut geste = None;
        if modifie {
            let (gauche, fin) = (Rect::new(r.x - h * 0.18, r.y, h, h), Rect::new(r.right() - h + h * 0.18, r.y, h, h));
            for (k, q, icone, teinte) in [(0, gauche, Icon::Disquette, c.accent), (1, fin, Icon::Abandonner, c.pale)] {
                let kid = sub_id(id, k);
                if self.ui.click(kid, q, Some(b.id)) {
                    geste = Some(k == 0);
                }
                if self.ui.pressed(kid) {
                    self.dl.rrect(q, self.theme.rayon(q.h), c.puce);
                }
                self.icon(q.inset(q.w * 0.2), icone, teinte);
            }
            x = gauche.right() + 4.0 * dp;
            droite = fin.x - 4.0 * dp;
        }
        let titre = self.raccourcir(nom, 16.0, droite - x);
        self.label(x, r.cy(), &titre, 16.0, if modifie { c.accent } else { c.texte });
        b.y += h + 4.0 * dp;
        geste
    }

    pub fn row_info(&mut self, b: &mut Body, id: Id, label: &str, swatch: Option<Color>, info: &str, selected: bool) -> bool {
        let (y, c) = (b.y, self.couleurs());
        let droite = if info.is_empty() { 0.0 } else { self.measure(info, 14.0) + 10.0 * self.dp };
        let clicked = self.ligne_liste(b, id, label, swatch, selected, droite);
        if !info.is_empty() {
            let cy = y + (b.y - y) / 2.0;
            self.text_right(b.x + b.w, cy, info, 14.0, c.pale);
        }
        clicked
    }

    /// Une ligne d'un arbre (les étapes du modeleur) : les traits de l'arbre, le
    /// rôle dans le parent (pâle), une pastille si l'étape est en défaut, le nom, à
    /// droite un résumé s'il tient ; dessous, en retrait, des lignes de détail (en
    /// rouge celles qui alertent). Renvoie vrai au toucher.
    pub fn ligne_arbre(&mut self, b: &mut Body, id: Id, l: &LigneArbre) -> bool {
        let (dp, k, c) = (self.dp, self.theme.texte, self.couleurs());
        let pas = 18.0 * dp;
        let rouge: Color = [0xD0, 0x3A, 0x3A, 255];
        let h1 = (34.0 * dp * k).round();
        let hd = 19.0 * dp * k;
        let x_nom = b.x + l.niveau as f32 * pas + if l.niveau > 0 { 4.0 * dp } else { 0.0 };
        let x_det = b.x + (l.niveau as f32 + 1.0) * pas;
        let px = self.px(13.5);
        let mut details: Vec<(String, bool)> = Vec::new();
        for (t, alerte) in &l.details {
            for x in self.text.wrap(t, px, (b.x + b.w - x_det).max(40.0 * dp)) {
                details.push((x, *alerte));
            }
        }
        let haut = h1 + details.len() as f32 * hd + if details.is_empty() { 0.0 } else { 6.0 * dp };
        let r = Rect::new(b.rect.x, b.y, b.rect.w, haut);
        let clicked = self.ui.click(id, r, Some(b.id));
        if self.ui.pressed(id) || l.choisie {
            self.dl.rrect(r.inset(2.0 * dp), self.theme.rayon(h1) * 0.45, c.puce);
        }
        // Les traits : ceux des ancêtres qui continuent plus bas, puis le sien
        let trait_ = 1.4 * dp;
        let gris = c.pale;
        let (haut_y, bas_y, mi) = (r.y, r.y + haut, r.y + h1 / 2.0);
        for (i, continue_) in l.guides.iter().enumerate() {
            if *continue_ {
                let gx = b.x + i as f32 * pas + pas / 2.0;
                self.dl.line([gx, haut_y], [gx, bas_y], trait_, gris);
            }
        }
        if l.niveau > 0 {
            let gx = b.x + (l.niveau as f32 - 1.0) * pas + pas / 2.0;
            self.dl.line([gx, haut_y], [gx, if l.dernier { mi } else { bas_y }], trait_, gris);
            self.dl.line([gx, mi], [x_nom - 3.0 * dp, mi], trait_, gris);
        }
        if l.enfants {
            let gx = b.x + l.niveau as f32 * pas + pas / 2.0;
            self.dl.line([gx, mi + 10.0 * dp * k], [gx, bas_y], trait_, gris);
        }
        // Le rôle, la pastille, le nom ; le résumé à droite tant que le nom garde au
        // moins la moitié de la place (sinon le nom seul), le nom raccourci au besoin
        let mut x = x_nom;
        if !l.role.is_empty() {
            self.label(x, mi, &l.role, 13.5, if l.choisie { c.accent } else { c.pale });
            x += self.measure(&l.role, 13.5) + 6.0 * dp;
        }
        if l.defaut {
            let s = 9.0 * dp;
            self.dl.rrect(Rect::new(x, mi - s / 2.0, s, s), s / 2.0, rouge);
            x += s + 6.0 * dp;
        }
        let place = b.x + b.w - x;
        let resume = if l.resume.is_empty() { 0.0 } else { self.measure(&l.resume, 14.0) + 12.0 * dp };
        let montrer = resume > 0.0 && place - resume >= (place * 0.5).min(self.measure(&l.nom, 16.0));
        let nom = self.raccourcir(&l.nom, 16.0, if montrer { place - resume } else { place });
        self.label(x, mi, &nom, 16.0, if l.choisie { c.accent } else { c.texte });
        if montrer {
            self.text_right(b.x + b.w, mi, &l.resume, 14.0, c.pale);
        }
        let mut y = r.y + h1;
        for (t, alerte) in details {
            self.label(x_det, y + hd / 2.0 - 2.0 * dp, &t, 13.5, if alerte { rouge } else { c.pale });
            y += hd;
        }
        b.y += haut;
        clicked
    }

    /// Une rangée de pastilles de couleur, passant à la ligne s'il le faut ; la
    /// choisie est cerclée de l'accent. Avec `plus`, une pastille « + » les suit
    /// (son rang : le nombre de couleurs). Renvoie le rang de la pastille touchée.
    pub fn pastilles(&mut self, b: &mut Body, id: Id, couleurs: &[Color], choisie: Option<usize>, plus: bool) -> Option<usize> {
        let (dp, c) = (self.dp, self.couleurs());
        let s = 26.0 * dp;
        let ecart = 12.0 * dp;
        let h = s + 14.0 * dp;
        let (mut x, mut y) = (b.x + 4.0 * dp, b.y);
        let mut touche = None;
        for (i, col) in couleurs.iter().enumerate() {
            if x > b.x + 4.0 * dp && x + s > b.x + b.w {
                (x, y) = (b.x + 4.0 * dp, y + h);
            }
            let r = Rect::new(x, y + (h - s) / 2.0, s, s);
            let k = sub_id(id, i);
            if self.ui.click(k, r.inset(-5.0 * dp), Some(b.id)) {
                touche = Some(i);
            }
            if choisie == Some(i) || self.ui.pressed(k) {
                self.dl.rrect(r.inset(-5.0 * dp), s / 2.0 + 5.0 * dp, c.accent);
                self.dl.rrect(r.inset(-2.5 * dp), s / 2.0 + 2.5 * dp, c.fond);
            }
            // Un liseré, pour qu'une pastille blanche se voie sur fond clair
            self.dl.rrect(r.inset(-1.0 * dp), s / 2.0 + 1.0 * dp, c.ligne);
            self.dl.rrect(r, s / 2.0, *col);
            x += s + ecart;
        }
        if plus {
            if x > b.x + 4.0 * dp && x + s > b.x + b.w {
                (x, y) = (b.x + 4.0 * dp, y + h);
            }
            let r = Rect::new(x, y + (h - s) / 2.0, s, s);
            let k = sub_id(id, couleurs.len());
            if self.ui.click(k, r.inset(-5.0 * dp), Some(b.id)) {
                touche = Some(couleurs.len());
            }
            if choisie == Some(couleurs.len()) || self.ui.pressed(k) {
                self.dl.rrect(r.inset(-5.0 * dp), s / 2.0 + 5.0 * dp, c.accent);
                self.dl.rrect(r.inset(-2.5 * dp), s / 2.0 + 2.5 * dp, c.fond);
            }
            self.dl.rrect(r.inset(-1.0 * dp), s / 2.0 + 1.0 * dp, c.ligne);
            self.dl.rrect(r, s / 2.0, c.fond);
            self.icon(r.inset(s * 0.22), Icon::Plus, c.texte);
        }
        b.y = y + h;
        touche
    }

    /// Une rangée de liens texte, passant à la ligne s'il le faut. Renvoie le rang du
    /// lien touché.
    pub fn liens(&mut self, b: &mut Body, id: Id, liens: &[&str]) -> Option<usize> {
        self.liens_dans(b, id, liens, 36.0, 20.0, false)
    }

    /// Des liens serrés, pour les ateliers : rangées moins hautes, moins espacés.
    pub fn liens_serres(&mut self, b: &mut Body, id: Id, liens: &[&str]) -> Option<usize> {
        self.liens_dans(b, id, liens, 28.0, 16.0, false)
    }

    /// Une rangée de choix (2.10.1) : les éléments en couleur normale, ceux qui
    /// sont choisis (écrits « [nom] ») en couleur d'accent, sans les crochets.
    pub fn choix(&mut self, b: &mut Body, id: Id, liens: &[&str]) -> Option<usize> {
        self.liens_dans(b, id, liens, 36.0, 20.0, true)
    }

    /// Des choix serrés, pour les ateliers.
    pub fn choix_serres(&mut self, b: &mut Body, id: Id, liens: &[&str]) -> Option<usize> {
        self.liens_dans(b, id, liens, 28.0, 16.0, true)
    }

    /// Une rangée de choix posée dans un coin d'une vue (2.20) : en haut à
    /// gauche, ou en bas à droite ; sur un fond discret, repliée en plusieurs
    /// rangées au-delà de `largeur`. Le choisi s'écrit « [nom] », comme pour
    /// `choix`.
    pub fn choix_coin(&mut self, id: Id, zone: Rect, liens: &[&str], largeur: f32, bas_droite: bool) -> Option<usize> {
        let (dp, c) = (self.dp, self.couleurs());
        let taille = 14.0;
        let h = (26.0 * dp * self.theme.texte).round();
        let (ecart, m) = (14.0 * dp, 6.0 * dp);
        let items: Vec<(&str, bool, f32)> = liens
            .iter()
            .map(|l| {
                let choisi = l.len() > 2 && l.starts_with('[') && l.ends_with(']');
                let t = if choisi { &l[1..l.len() - 1] } else { *l };
                (t, choisi, self.measure(t, taille))
            })
            .collect();
        let mut rangees: Vec<Vec<usize>> = vec![Vec::new()];
        let mut lw = 0.0;
        for (i, it) in items.iter().enumerate() {
            let r = rangees.last_mut().unwrap();
            if !r.is_empty() && lw + ecart + it.2 > largeur {
                rangees.push(vec![i]);
                lw = it.2;
            } else {
                lw += if r.is_empty() { 0.0 } else { ecart } + it.2;
                r.push(i);
            }
        }
        let n = rangees.len();
        let mut fond = c.surface;
        fond[3] = 200;
        let mut touche = None;
        for (k, r) in rangees.iter().enumerate() {
            let wr: f32 = r.iter().map(|&i| items[i].2).sum::<f32>() + ecart * (r.len().max(1) - 1) as f32;
            let x0 = if bas_droite { zone.right() - m - 8.0 * dp - wr } else { zone.x + m + 8.0 * dp };
            let y = if bas_droite { zone.bottom() - m - (n - k) as f32 * h } else { zone.y + m + k as f32 * h };
            self.dl.rrect(Rect::new(x0 - 8.0 * dp, y, wr + 16.0 * dp, h), h * 0.3, fond);
            let mut x = x0;
            for &i in r {
                let (t, choisi, w) = items[i];
                let kid = sub_id(id, i);
                if self.ui.click(kid, Rect::new(x - ecart / 2.0, y, w + ecart, h), None) {
                    touche = Some(i);
                }
                let teinte = if choisi || self.ui.pressed(kid) { c.accent } else { c.texte };
                self.label(x, y + h / 2.0, t, taille, teinte);
                x += w + ecart;
            }
        }
        touche
    }

    fn liens_dans(&mut self, b: &mut Body, id: Id, liens: &[&str], hauteur: f32, ecart: f32, choix: bool) -> Option<usize> {
        let (dp, c) = (self.dp, self.couleurs());
        let h = hauteur * dp * self.theme.texte;
        let ecart = ecart * dp;
        let (mut x, mut y) = (b.x, b.y);
        let mut touche = None;
        for (i, l) in liens.iter().enumerate() {
            // Un choix : « [nom] » est l'élément choisi
            let choisi = choix && l.len() > 2 && l.starts_with('[') && l.ends_with(']');
            let l = if choisi { &l[1..l.len() - 1] } else { *l };
            let w = self.measure(l, 15.0);
            if x > b.x && x + w > b.x + b.w {
                (x, y) = (b.x, y + h);
            }
            let zone = Rect::new(x - 8.0 * dp, y, w + 16.0 * dp, h);
            let k = sub_id(id, i);
            if self.ui.click(k, zone, Some(b.id)) {
                touche = Some(i);
            }
            let teinte = match (self.ui.pressed(k), choix && !choisi) {
                (true, true) => c.accent,
                (true, false) => c.texte,
                (false, true) => c.texte,
                (false, false) => c.accent,
            };
            self.label(x, y + h / 2.0, l, 15.0, teinte);
            x += w + ecart;
        }
        b.y = y + h;
        touche
    }

    /// Un en-tête de section repliable (4.80) : un chevron (› replié, ⌄ déplié)
    /// devant le titre, et un lien à droite s'il y en a un. Rend (le titre touché :
    /// basculer, le lien touché).
    pub fn section_repliable(&mut self, b: &mut Body, id: Id, title: &str, ouvert: bool, lien: Option<&str>) -> (bool, bool) {
        let (dp, c, k) = (self.dp, self.couleurs(), self.theme.texte);
        let y0 = b.y;
        let cy = y0 + (10.0 + 12.0 * k) * dp;
        let retrait = 18.0 * dp;
        self.label(b.x + retrait, cy, title, 12.5, c.pale);
        let (cx0, u) = (b.x + 6.0 * dp, 3.2 * dp);
        let (a, m, z) = if ouvert {
            ([cx0 - u, cy - u / 2.0], [cx0, cy + u / 2.0], [cx0 + u, cy - u / 2.0])
        } else {
            ([cx0 - u / 2.0, cy - u], [cx0 + u / 2.0, cy], [cx0 - u / 2.0, cy + u])
        };
        self.dl.line(a, m, 1.5 * dp, c.pale);
        self.dl.line(m, z, 1.5 * dp, c.pale);
        b.y += (20.0 + 18.0 * k) * dp;
        let w_lien = lien.map_or(0.0, |l| self.measure(l, 14.0) + 24.0 * dp);
        let bascule = self.ui.click(id, Rect::new(b.x - 8.0 * dp, y0, b.w + 8.0 * dp - w_lien, b.y - y0), Some(b.id));
        let mut touche = false;
        if let Some(l) = lien {
            let w = self.measure(l, 14.0);
            let lid = sub_id(id, 1);
            touche = self.ui.click(lid, Rect::new(b.x + b.w - w - 12.0 * dp, cy - 18.0 * dp, w + 24.0 * dp, 36.0 * dp), Some(b.id));
            self.text_right(b.x + b.w, cy, l, 14.0, if self.ui.pressed(lid) { c.texte } else { c.accent });
        }
        (bascule, touche)
    }

    /// Le contour d'un rectangle arrondi (4.80), d'épaisseur `trait_` : quatre
    /// bandes et quatre quarts d'anneau, par-dessus ce qui est déjà dessiné.
    pub fn cadre(&mut self, r: Rect, rayon: f32, trait_: f32, color: Color) {
        let rad = rayon.min(r.w / 2.0).min(r.h / 2.0).max(trait_);
        let t = trait_;
        self.dl.rrect(Rect::new(r.x + rad, r.y, r.w - 2.0 * rad, t), 0.0, color);
        self.dl.rrect(Rect::new(r.x + rad, r.bottom() - t, r.w - 2.0 * rad, t), 0.0, color);
        self.dl.rrect(Rect::new(r.x, r.y + rad, t, r.h - 2.0 * rad), 0.0, color);
        self.dl.rrect(Rect::new(r.right() - t, r.y + rad, t, r.h - 2.0 * rad), 0.0, color);
        let q = std::f32::consts::FRAC_PI_2;
        let (r0, r1) = ((rad - t).max(0.0), rad);
        self.dl.secteur([r.x + rad, r.y + rad], r0, r1, 2.0 * q, 3.0 * q, 0.0, color);
        self.dl.secteur([r.right() - rad, r.y + rad], r0, r1, 3.0 * q, 4.0 * q, 0.0, color);
        self.dl.secteur([r.right() - rad, r.bottom() - rad], r0, r1, 0.0, q, 0.0, color);
        self.dl.secteur([r.x + rad, r.bottom() - rad], r0, r1, q, 2.0 * q, 0.0, color);
    }

    /// Des liens à icône (4.80.1), en couleur normale (l'accent à l'appui) : une
    /// icône devant chaque libellé. Rend celui qui est touché.
    pub fn liens_icones(&mut self, b: &mut Body, id: Id, liens: &[(Icon, &str)]) -> Option<usize> {
        let (dp, c, k) = (self.dp, self.couleurs(), self.theme.texte);
        let h = 36.0 * dp * k;
        let (ic, entre, ecart) = (18.0 * dp * k, 6.0 * dp, 22.0 * dp);
        let (mut x, mut y) = (b.x, b.y);
        let mut touche = None;
        for (i, (icone, l)) in liens.iter().enumerate() {
            let w = ic + entre + self.measure(l, 15.0);
            if x > b.x && x + w > b.x + b.w {
                (x, y) = (b.x, y + h);
            }
            let kid = sub_id(id, i);
            if self.ui.click(kid, Rect::new(x - 8.0 * dp, y, w + 16.0 * dp, h), Some(b.id)) {
                touche = Some(i);
            }
            let teinte = if self.ui.pressed(kid) { c.accent } else { c.texte };
            self.icon(Rect::new(x, y + (h - ic) / 2.0, ic, ic), *icone, teinte);
            self.label(x + ic + entre, y + h / 2.0, l, 15.0, teinte);
            x += w + ecart;
        }
        b.y = y + h;
        touche
    }

    /// Un interrupteur à icônes (4.90) : une rangée de segments sur fond de puce ;
    /// le segment choisi, plein à la couleur d'accent, montre aussi son libellé,
    /// les autres leur icône seule. Rend le segment touché (autre que le choisi).
    pub fn bascule_icones(&mut self, b: &mut Body, id: Id, items: &[(Icon, &str)], choisi: usize) -> Option<usize> {
        let (dp, c) = (self.dp, self.couleurs());
        let h = (self.commande() * 0.8).round();
        let (ic, seg, pad) = (h * 0.6, h * 1.2, h * 0.28);
        let large = |s: &mut Self, l: &str| pad + ic + 6.0 * dp + s.measure(l, 14.0) + pad;
        let r = Rect::new(b.x, b.y + 3.0 * dp, 0.0, h);
        let total: f32 = items.iter().enumerate().map(|(i, x)| if i == choisi { large(self, x.1) } else { seg }).sum();
        self.dl.rrect(Rect::new(r.x, r.y, total, h), self.theme.rayon(h), c.puce);
        let (mut x, mut touche) = (r.x, None);
        for (i, (icone, l)) in items.iter().enumerate() {
            let w = if i == choisi { large(self, l) } else { seg };
            let s = Rect::new(x, r.y, w, h);
            let k = sub_id(id, i);
            if self.ui.click(k, s, Some(b.id)) && i != choisi {
                touche = Some(i);
            }
            if i == choisi {
                let p = s.inset(2.5 * dp);
                self.dl.rrect(p, self.theme.rayon(p.h), c.accent);
                self.icon(Rect::new(s.x + pad, s.cy() - ic / 2.0, ic, ic), *icone, c.surface);
                self.label(s.x + pad + ic + 6.0 * dp, s.cy(), l, 14.0, c.surface);
            } else {
                let teinte = if self.ui.pressed(k) { c.accent } else { c.pale };
                self.icon(Rect::new(s.cx() - ic / 2.0, s.cy() - ic / 2.0, ic, ic), *icone, teinte);
            }
            x += w;
        }
        b.y = r.bottom() + 3.0 * dp;
        touche
    }

    /// Titre de section avec, à droite, un lien texte. Renvoie vrai à l'appui du lien.
    pub fn section_lien(&mut self, b: &mut Body, id: Id, title: &str, lien: &str) -> bool {
        let y0 = b.y;
        self.section(b, title);
        let c = self.couleurs();
        let w = self.measure(lien, 14.0);
        let cy = y0 + (10.0 + 12.0 * self.theme.texte) * self.dp;
        let zone = Rect::new(b.x + b.w - w - 12.0 * self.dp, cy - 18.0 * self.dp, w + 24.0 * self.dp, 36.0 * self.dp);
        let clicked = self.ui.click(id, zone, Some(b.id));
        self.text_right(b.x + b.w, cy, lien, 14.0, if self.ui.pressed(id) { c.texte } else { c.accent });
        clicked
    }

    /// Texte pâle et plus petit, en retrait : le détail d'une ligne.
    pub fn note(&mut self, b: &mut Body, s: &str) {
        let (px, c, k) = (self.px(13.5), self.couleurs(), self.theme.texte);
        let retrait = 12.0 * self.dp;
        for line in self.text.wrap(s, px, b.w - retrait) {
            self.label(b.x + retrait, b.y + 9.0 * self.dp * k, &line, 13.5, c.pale);
            b.y += 19.0 * self.dp * k;
        }
        b.y += 4.0 * self.dp;
    }

    /// Une note dépliable : un chevron (› replié, ⌄ déplié), la ligne `tete` +
    /// `reste` (`tete` en rouge s'il alerte), puis, dépliée, les `details`. Vrai au
    /// toucher de la ligne.
    /// Une branche de l'arbre du panneau Briques (7.40) : un chevron (› repliée,
    /// ⌄ dépliée), son nom et, en pâle, son compte ; toute la largeur se touche.
    /// Rend vrai si elle est touchée.
    pub fn branche(&mut self, b: &mut Body, id: Id, titre: &str, compte: &str, ouvert: bool) -> bool {
        let (dp, c, k) = (self.dp, self.couleurs(), self.theme.texte);
        let h = (34.0 * dp * k).round();
        let r = Rect::new(b.rect.x, b.y, b.rect.w, h);
        let touche = self.ui.click(id, r, Some(b.id));
        if self.ui.pressed(id) {
            self.dl.rrect(r.inset(2.0 * dp), self.theme.rayon(r.h) * 0.45, c.puce);
        }
        let (cx0, cy, u) = (b.x + 7.0 * dp, r.cy(), 3.8 * dp);
        let (a, m, z) = if ouvert {
            ([cx0 - u, cy - u / 2.0], [cx0, cy + u / 2.0], [cx0 + u, cy - u / 2.0])
        } else {
            ([cx0 - u / 2.0, cy - u], [cx0 + u / 2.0, cy], [cx0 - u / 2.0, cy + u])
        };
        self.dl.line(a, m, 1.7 * dp, c.texte);
        self.dl.line(m, z, 1.7 * dp, c.texte);
        let x = b.x + 22.0 * dp;
        let wc = if compte.is_empty() { 0.0 } else { self.measure(compte, 13.5) + 10.0 * dp };
        let titre = self.raccourcir(titre, 16.0, b.x + b.w - x - wc);
        self.label(x, cy, &titre, 16.0, c.texte);
        if !compte.is_empty() {
            let w = self.measure(&titre, 16.0);
            self.label(x + w + 10.0 * dp, cy, compte, 13.5, c.pale);
        }
        b.y += h;
        touche
    }

    /// Le titre d'une série du panneau Briques (7.40), sur une ligne, au-dessus de
    /// ses dimensions.
    pub fn titre_serie(&mut self, b: &mut Body, titre: &str) {
        let (dp, c, k) = (self.dp, self.couleurs(), self.theme.texte);
        let h = (24.0 * dp * k).round();
        let titre = self.raccourcir(titre, 16.0, b.w);
        self.label(b.x, b.y + h / 2.0 + 2.0 * dp, &titre, 16.0, c.texte);
        b.y += h;
    }

    pub fn note_depliable(&mut self, b: &mut Body, id: Id, ouvert: bool, tete: &str, reste: &str, alerte: bool, details: &[String]) -> bool {
        let (px, c, k, dp) = (self.px(13.5), self.couleurs(), self.theme.texte, self.dp);
        let rouge: Color = [0xD0, 0x3A, 0x3A, 255];
        let retrait = 26.0 * dp;
        let y0 = b.y;
        let lignes = self.text.wrap(&format!("{tete}{reste}"), px, b.w - retrait);
        for (i, line) in lignes.iter().enumerate() {
            let y = b.y + 9.0 * dp * k;
            match line.strip_prefix(tete).filter(|_| i == 0 && alerte) {
                Some(suite) => {
                    self.label(b.x + retrait, y, tete, 13.5, rouge);
                    let w = self.measure(tete, 13.5);
                    self.label(b.x + retrait + w, y, suite, 13.5, c.pale);
                }
                None => self.label(b.x + retrait, y, line, 13.5, c.pale),
            }
            b.y += 19.0 * dp * k;
        }
        // Le chevron, au milieu de la première ligne
        let (cx0, cy0, u) = (b.x + 15.0 * dp, y0 + 9.0 * dp * k, 3.5 * dp);
        let (a, m, z) = if ouvert {
            ([cx0 - u, cy0 - u / 2.0], [cx0, cy0 + u / 2.0], [cx0 + u, cy0 - u / 2.0])
        } else {
            ([cx0 - u / 2.0, cy0 - u], [cx0 + u / 2.0, cy0], [cx0 - u / 2.0, cy0 + u])
        };
        let trait_ = 1.6 * dp;
        self.dl.line(a, m, trait_, c.pale);
        self.dl.line(m, z, trait_, c.pale);
        let zone = Rect::new(b.x, y0 - 4.0 * dp, b.w, b.y - y0 + 8.0 * dp);
        let touche = self.ui.click(id, zone, Some(b.id));
        if ouvert {
            for d in details {
                for line in self.text.wrap(d, px, b.w - retrait - 12.0 * dp) {
                    self.label(b.x + retrait + 12.0 * dp, b.y + 9.0 * dp * k, &line, 13.5, c.pale);
                    b.y += 19.0 * dp * k;
                }
            }
        }
        b.y += 4.0 * dp;
        touche
    }

    /// Une note dont le premier terme, `tete`, est en rouge s'il alerte.
    pub fn note_tete(&mut self, b: &mut Body, tete: &str, reste: &str, alerte: bool) {
        let (px, c, k) = (self.px(13.5), self.couleurs(), self.theme.texte);
        let rouge: Color = [0xD0, 0x3A, 0x3A, 255];
        let retrait = 12.0 * self.dp;
        let lignes = self.text.wrap(&format!("{tete}{reste}"), px, b.w - retrait);
        for (i, line) in lignes.iter().enumerate() {
            let y = b.y + 9.0 * self.dp * k;
            match line.strip_prefix(tete).filter(|_| i == 0 && alerte) {
                Some(suite) => {
                    self.label(b.x + retrait, y, tete, 13.5, rouge);
                    let w = self.measure(tete, 13.5);
                    self.label(b.x + retrait + w, y, suite, 13.5, c.pale);
                }
                None => self.label(b.x + retrait, y, line, 13.5, c.pale),
            }
            b.y += 19.0 * self.dp * k;
        }
        b.y += 4.0 * self.dp;
    }

    pub fn toggle(&mut self, b: &mut Body, id: Id, label: &str, value: &mut bool) {
        let r = Rect::new(b.x, b.y, b.w, (self.theme.ligne * self.dp).round());
        let c = self.couleurs();
        if self.ui.click(id, r, Some(b.id)) {
            *value = !*value;
        }
        self.label(b.x, r.cy(), label, 16.0, c.texte);
        let (w, h) = (46.0 * self.dp, 26.0 * self.dp);
        let track = Rect::new(r.right() - w, r.cy() - h / 2.0, w, h);
        let rt = self.theme.rayon(h);
        self.dl.rrect(track, rt, if *value { c.accent } else { c.ligne });
        let k = h - 6.0 * self.dp;
        let kx = if *value { track.right() - k - 3.0 * self.dp } else { track.x + 3.0 * self.dp };
        self.dl.rrect(Rect::new(kx, track.y + 3.0 * self.dp, k, k), self.theme.rayon(k), if *value { c.sur_accent } else { c.surface });
        b.y += r.h;
    }

    /// Curseur. Il laisse à sa gauche une marge de la taille d'une pastille et de son
    /// écart : le doigt y fait défiler la colonne, même quand les curseurs se suivent.
    pub fn slider(&mut self, b: &mut Body, id: Id, label: &str, shown: &str, value: &mut f32, lo: f32, hi: f32) {
        let marge = (self.commande() + self.ecart()).min(b.w * 0.4);
        let r = Rect::new(b.x + marge, b.y, b.w - marge, (64.0 * self.dp * self.theme.texte.max(1.0)).round());
        let c = self.couleurs();
        let ty = r.y + 16.0 * self.dp * self.theme.texte;
        self.label(r.x, ty, label, 16.0, c.texte);
        self.text_right(r.right(), ty, shown, 14.0, c.pale);
        let track_y = r.bottom() - 20.0 * self.dp;
        let knob = 11.0 * self.dp;
        let (x0, x1) = (r.x + knob, r.right() - knob);
        if let Some(d) = self.ui.drag(id, r) {
            *value = lo + ((d.x - x0) / (x1 - x0)).clamp(0.0, 1.0) * (hi - lo);
        }
        let t = 4.0 * self.dp;
        let at = x0 + (*value - lo) / (hi - lo) * (x1 - x0);
        self.dl.rrect(Rect::new(x0, track_y - t / 2.0, x1 - x0, t), t / 2.0, c.ligne);
        self.dl.rrect(Rect::new(x0, track_y - t / 2.0, at - x0, t), t / 2.0, c.accent);
        let grow = if self.ui.pressed(id) { 2.0 * self.dp } else { 0.0 };
        self.dl.rrect(Rect::new(at - knob - grow, track_y - knob - grow, 2.0 * (knob + grow), 2.0 * (knob + grow)), self.theme.rayon(2.0 * (knob + grow)), c.accent);
        b.y += r.h;
    }

    /// Un curseur posé dans `r`, par-dessus une vue : le libellé et la valeur
    /// montrée à gauche, la glissière à droite. `cran` (s'il est positif) fait
    /// sauter la valeur de cran en cran, comptés depuis zéro. Vrai quand le doigt
    /// change la valeur.
    #[allow(clippy::too_many_arguments)]
    /// Une réglette de largeur `w` met son nom et sa valeur au-dessus de sa piste :
    /// il lui faut alors plus de hauteur.
    pub fn curseur_etroit(&self, w: f32) -> bool {
        w < 260.0 * self.dp
    }

    pub fn curseur(&mut self, id: Id, r: Rect, libelle: &str, montre: &str, valeur: &mut f32, lo: f32, hi: f32, cran: f32) -> bool {
        let (c, dp) = (self.couleurs(), self.dp);
        let [sr, sg, sb, _] = c.surface;
        self.dl.rrect(r, self.theme.rayon(r.h.min(48.0 * dp)) * 0.5, [sr, sg, sb, 215]);
        let pad = 10.0 * dp;
        let knob = 10.0 * dp;
        // Étroite : le nom et la valeur au-dessus de la piste, sur toute la largeur
        let (x0, x1, cy) = if self.curseur_etroit(r.w) {
            let haut = r.y + r.h * 0.3;
            let montre_w = self.measure(montre, 13.0);
            let nom = self.raccourcir(libelle, 13.0, (r.w - 3.0 * pad - montre_w).max(0.0));
            self.label(r.x + pad, haut, &nom, 13.0, c.texte);
            self.text_right(r.right() - pad, haut, montre, 13.0, c.pale);
            (r.x + pad + knob, r.right() - pad - knob, r.y + r.h * 0.72)
        } else {
            let lw = (r.w * 0.4).min(170.0 * dp);
            self.label(r.x + pad, r.cy(), libelle, 14.0, c.texte);
            self.text_right(r.x + lw, r.cy(), montre, 14.0, c.pale);
            (r.x + lw + pad + knob, r.right() - pad - knob, r.cy())
        };
        let avant = *valeur;
        if let Some(d) = self.ui.drag(id, r) {
            let mut v = lo + ((d.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0) * (hi - lo);
            if cran > 0.0 {
                v = ((v / cran).round() * cran).clamp(lo, hi);
            }
            *valeur = v;
        }
        let t = 4.0 * dp;
        let at = x0 + ((*valeur - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0) * (x1 - x0);
        self.dl.rrect(Rect::new(x0, cy - t / 2.0, x1 - x0, t), t / 2.0, c.ligne);
        let grow = if self.ui.pressed(id) { 2.0 * dp } else { 0.0 };
        let k = knob + grow;
        self.dl.rrect(Rect::new(at - k, cy - k, 2.0 * k, 2.0 * k), self.theme.rayon(2.0 * k), c.accent);
        *valeur != avant
    }

    pub fn button(&mut self, b: &mut Body, id: Id, label: &str) -> bool {
        let r = Rect::new(b.x, b.y + (self.theme.marge * 0.4 * self.dp).round(), b.w, self.commande());
        let c = self.couleurs();
        let clicked = self.ui.click(id, r, Some(b.id));
        self.dl.rrect(r, self.theme.rayon(r.h), if self.ui.pressed(id) { c.ligne } else { c.puce });
        self.centered(r, label, 15.0, c.accent);
        b.y += r.h + (self.theme.marge * 1.2 * self.dp).round();
        clicked
    }
}

/// Le tracé de la corbeille (dev-rust/icons/s1p--corbeille.svg, dans le style d'iconoir).
const ICONOIR_CUBE_COUPE: &str = "M3.52844 7.29346L9 10.3332 M22 2L20 2 M12 12L12 10C12 6.45478 14.3061 3.44817 17.5 2.39838 M22 12L20 12 M12 22L12 20C12 16.4548 14.3061 13.4482 17.5 12.3984 M12 22L3.30861 17.1715C3.11813 17.0656 3 16.8649 3 16.647L2.99998 7.35304C2.99998 7.13514 3.11812 6.93437 3.3086 6.82855L11.7086 2.16188C11.8898 2.06121 12.1102 2.06121 12.2914 2.16188L15 3.66667 M12 11.9999L3.52842 7.29346 M12 21L12 12 M15 13.5L15 4";
// Les arcs des coins arrondis d'iconoir deviennent des segments (le tracé ne
// connaît pas « a »).
const ICONOIR_BOITE_POINT: &str = "M21 7.353V16.647L20.691 17.172L12.291 21.838L11.709 21.838L3.309 17.172L3 16.647V7.353L3.309 6.829L11.709 2.162L12.291 2.162L20.691 6.829Z M3.528 7.294L11.708 11.838L12.291 11.838L20.5 7.278 M12 21V12 M3.6 17C3.6 17.331 3.331 17.6 3 17.6C2.669 17.6 2.4 17.331 2.4 17C2.4 16.669 2.669 16.4 3 16.4C3.331 16.4 3.6 16.669 3.6 17Z";
const S1P_LISTE_SLOTS: &str = "M5 4.5C5.82843 4.5 6.5 5.17157 6.5 6C6.5 6.82843 5.82843 7.5 5 7.5C4.17157 7.5 3.5 6.82843 3.5 6C3.5 5.17157 4.17157 4.5 5 4.5Z M5 10.5C5.82843 10.5 6.5 11.1716 6.5 12C6.5 12.8284 5.82843 13.5 5 13.5C4.17157 13.5 3.5 12.8284 3.5 12C3.5 11.1716 4.17157 10.5 5 10.5Z M5 16.5C5.82843 16.5 6.5 17.1716 6.5 18C6.5 18.8284 5.82843 19.5 5 19.5C4.17157 19.5 3.5 18.8284 3.5 18C3.5 17.1716 4.17157 16.5 5 16.5Z M10 6H20.5 M10 12H20.5 M10 18H16.5";
const S1P_BRIQUE: &str = "M3 10.6C3 10.27 3.27 10 3.6 10H20.4C20.729999999999997 10 21 10.27 21 10.6V19.4C21 19.729999999999997 20.729999999999997 20 20.4 20H3.6C3.27 20 3 19.729999999999997 3 19.4Z M5.5 10V7.1C5.5 6.77 5.77 6.5 6.1 6.5H8.9C9.23 6.5 9.5 6.77 9.5 7.1V10 M14.5 10V7.1C14.5 6.77 14.77 6.5 15.1 6.5H17.9C18.229999999999997 6.5 18.5 6.77 18.5 7.1V10";
const S1P_MECA: &str = "M18.581 10.288L20.871 10.48L20.871 13.52L18.581 13.712L17.864 15.443L19.347 17.198L17.198 19.347L15.443 17.864L13.712 18.581L13.52 20.871L10.48 20.871L10.288 18.581L8.557 17.864L6.802 19.347L4.653 17.198L6.136 15.443L5.419 13.712L3.129 13.52L3.129 10.48L5.419 10.288L6.136 8.557L4.653 6.802L6.802 4.653L8.557 6.136L10.288 5.419L10.48 3.129L13.52 3.129L13.712 5.419L15.443 6.136L17.198 4.653L19.347 6.802L17.864 8.557Z M15 12L14.772 13.148L14.121 14.121L13.148 14.772L12 15L10.852 14.772L9.879 14.121L9.228 13.148L9 12L9.228 10.852L9.879 9.879L10.852 9.228L12 9L13.148 9.228L14.121 9.879L14.772 10.852Z";
const S1P_CONSTRUCTIONS: &str = "M3 15.6C3 15.27 3.27 15 3.6 15H20.4C20.729999999999997 15 21 15.27 21 15.6V20.4C21 20.729999999999997 20.729999999999997 21 20.4 21H3.6C3.27 21 3 20.729999999999997 3 20.4Z M4 15V13.1C4 12.77 4.27 12.5 4.6 12.5H5.9C6.23 12.5 6.5 12.77 6.5 13.1V15 M17.5 15V13.1C17.5 12.77 17.770000000000003 12.5 18.1 12.5H19.4C19.729999999999997 12.5 20 12.77 20 13.1V15 M7 9.6C7 9.27 7.27 9 7.6 9H16.4C16.729999999999997 9 17 9.27 17 9.6V14.4C17 14.73 16.729999999999997 15 16.4 15H7.6C7.27 15 7 14.73 7 14.4Z M8.5 9V7.1C8.5 6.77 8.77 6.5 9.1 6.5H10.4C10.73 6.5 11 6.77 11 7.1V9 M13 9V7.1C13 6.77 13.27 6.5 13.6 6.5H14.9C15.23 6.5 15.5 6.77 15.5 7.1V9";
const S1P_ASSEMBLEUR: &str = "M7 3.6C7 3.27 7.27 3 7.6 3H16.4C16.729999999999997 3 17 3.27 17 3.6V6.9C17 7.23 16.729999999999997 7.5 16.4 7.5H7.6C7.27 7.5 7 7.23 7 6.9Z M12 9.5V13.5 M10 11.5L12 13.5L14 11.5 M3 17.6C3 17.270000000000003 3.27 17 3.6 17H20.4C20.729999999999997 17 21 17.270000000000003 21 17.6V20.9C21 21.229999999999997 20.729999999999997 21.5 20.4 21.5H3.6C3.27 21.5 3 21.229999999999997 3 20.9Z M4.5 17V15.6C4.5 15.27 4.77 15 5.1 15H7.4C7.73 15 8 15.27 8 15.6V17 M16 17V15.6C16 15.27 16.270000000000003 15 16.6 15H18.9C19.229999999999997 15 19.5 15.27 19.5 15.6V17";
const S1P_ETAPES: &str = "M4.6 3H9.4C9.73137 3 10 3.26863 10 3.6V6.4C10 6.73137 9.73137 7 9.4 7H4.6C4.26863 7 4 6.73137 4 6.4V3.6C4 3.26863 4.26863 3 4.6 3Z M7 7V18H12 M7 12H12 M12.6 10H19.4C19.7314 10 20 10.2686 20 10.6V13.4C20 13.7314 19.7314 14 19.4 14H12.6C12.2686 14 12 13.7314 12 13.4V10.6C12 10.2686 12.2686 10 12.6 10Z M12.6 16H19.4C19.7314 16 20 16.2686 20 16.6V19.4C20 19.7314 19.7314 20 19.4 20H12.6C12.2686 20 12 19.7314 12 19.4V16.6C12 16.2686 12.2686 16 12.6 16Z";
const S1P_GRAPHE: &str = "M3.4 6.5C3.4 5.06 4.56 3.9 6 3.9C7.44 3.9 8.6 5.06 8.6 6.5C8.6 7.94 7.44 9.1 6 9.1C4.56 9.1 3.4 7.94 3.4 6.5Z M15.4 9C15.4 7.56 16.56 6.4 18 6.4C19.44 6.4 20.6 7.56 20.6 9C20.6 10.44 19.44 11.6 18 11.6C16.56 11.6 15.4 10.44 15.4 9Z M6.4 18C6.4 16.56 7.56 15.4 9 15.4C10.44 15.4 11.6 16.56 11.6 18C11.6 19.44 10.44 20.6 9 20.6C7.56 20.6 6.4 19.44 6.4 18Z M8.55 7.03L15.45 8.47 M16.16 10.84L10.84 16.16 M6.66 9.02L8.34 15.48";
const S1P_RECETTE: &str = "M3.5 6H13.5 M3.5 12H13.5 M3.5 18H13.5 M18.5 4V8 M16.5 6H20.5 M16.5 12H20.5 M16.5 18H20.5";
const ICONOIR_COPIER: &str = "M19.4 20H9.6C9.26863 20 9 19.7314 9 19.4V9.6C9 9.26863 9.26863 9 9.6 9H19.4C19.7314 9 20 9.26863 20 9.6V19.4C20 19.7314 19.7314 20 19.4 20Z M15 9V4.6C15 4.26863 14.7314 4 14.4 4H4.6C4.26863 4 4 4.26863 4 4.6V14.4C4 14.7314 4.26863 15 4.6 15H9";
const S1P_COURONNE: &str = "M4.5 18.5L3 7.5L8.5 11.5L12 4.5L15.5 11.5L21 7.5L19.5 18.5Z M4.5 21.5H19.5";
const S1P_CHOSE_LIBRE: &str = "M13.87 3.54L18.63 6.21 M20.5 9.34L20.5 14.66 M18.63 17.8L13.87 20.45 M10.13 20.45L5.37 17.8 M3.5 14.66L3.5 9.34 M5.37 6.21L10.13 3.54 M10.13 10.96L5.37 8.29 M13.87 10.96L18.63 8.29 M12 14.09L12 19.41";
const S1P_PLUS: &str = "M12 5V19 M5 12H19";
const S1P_MOINS: &str = "M5 12H19";
const S1P_ET: &str = "M18.5 19.5L8.9 9.9C7.6 8.6 7.5 6.5 8.8 5.2C10.1 3.9 12.3 4.1 13.3 5.6C14.2 7 13.6 8.7 12.2 9.6L8.2 12.2C6.3 13.4 5.6 15.9 6.8 17.8C8.1 19.9 11 20.3 13 18.7L17.8 13.8";
const S1P_DEPLACER: &str = "M12 3V21 M3 12H21 M9.5 5.5L12 3L14.5 5.5 M9.5 18.5L12 21L14.5 18.5 M5.5 9.5L3 12L5.5 14.5 M18.5 9.5L21 12L18.5 14.5";
const S1P_TOURNER: &str = "M20 12C20 16.42 16.42 20 12 20C7.58 20 4 16.42 4 12C4 7.58 7.58 4 12 4C14.7 4 17.1 5.34 18.55 7.4 M19 3V7.75H14.25";
const S1P_ECHELLE: &str = "M3.5 20.5V14.5H9.5V20.5Z M3.5 10.5V3.5H20.5V20.5H13.5 M12 12L19 5 M14.5 5H19V9.5";
const S1P_REPETER: &str = "M3 9.5H8V14.5H3Z M9.5 9.5H14.5V14.5H9.5Z M16 9.5H21V14.5H16Z";
const S1P_RETOURNER: &str = "M12 3.5L18 9.5H6Z M12 20.5L6 14.5H18Z M3 12H5 M8 12H10 M14 12H16 M19 12H21";
// Les commandes relatives de tdesign (h, v, l, m) rendues absolues.
const TDESIGN_DOSSIER_IMPORT: &str = "M13 20L22 20L22 6L11 6L9 3.5L2 3.5L2 11.75 M6.042 21.502L9.502 18.002L6.042 14.502 M8.3 18.002L0.998 18.002";
/// dev-rust/icons/tabler--palette.svg, ses arcs changés en segments.
const TABLER_PALETTE: &str = "M12 21 L10.244 20.827 L8.556 20.315 L7 19.483 L5.636 18.364 L4.517 17 L3.685 15.444 L3.173 13.756 L3 12 L3.173 10.244 L3.685 8.556 L4.517 7 L5.636 5.636 L7 4.517 L8.556 3.685 L10.244 3.173 L12 3 C16.97 3 21 6.582 21 11 C21 12.06 20.526 13.078 19.682 13.828 C18.838 14.578 17.693 15 16.5 15 L14 15 L13.141 15.178 L12.442 15.707 L12.035 16.484 L12.001 17.361 L12.344 18.168 L13 18.75 L13.349 19.287 L13.4 19.925 L13.14 20.51 L12.632 20.9 L12 21 M9.5 10.5 L9.207 11.207 L8.5 11.5 L7.793 11.207 L7.5 10.5 L7.793 9.793 L8.5 9.5 L9.207 9.793 L9.5 10.5 M13.5 7.5 L13.207 8.207 L12.5 8.5 L11.793 8.207 L11.5 7.5 L11.793 6.793 L12.5 6.5 L13.207 6.793 L13.5 7.5 M17.5 10.5 L17.207 11.207 L16.5 11.5 L15.793 11.207 L15.5 10.5 L15.793 9.793 L16.5 9.5 L17.207 9.793 L17.5 10.5";
/// dev-rust/icons/tabler--script.svg et tabler--eye.svg, arcs et courbes changés
/// en segments et en courbes cubiques.
const TABLER_SCRIPT: &str = "M17 20 L6 20 L5.073 19.853 L4.237 19.427 L3.573 18.763 L3.147 17.927 L3 17 L3.147 16.073 L3.573 15.237 L4.237 14.573 L5.073 14.147 L6 14 L17 14 L16.073 14.147 L15.237 14.573 L14.573 15.237 L14.147 16.073 L14 17 L14.147 17.927 L14.573 18.763 L15.237 19.427 L16.073 19.853 L17 20 L18 20 L18.469 19.963 L18.927 19.853 L19.362 19.673 L19.763 19.427 L20.121 19.121 L20.427 18.763 L20.673 18.362 L20.853 17.927 L20.963 17.469 L21 17 L21 6 L20.975 5.687 L20.902 5.382 L20.782 5.092 L20.618 4.824 L20.414 4.586 L20.176 4.382 L19.908 4.218 L19.618 4.098 L19.313 4.025 L19 4 L9 4 L8.687 4.025 L8.382 4.098 L8.092 4.218 L7.824 4.382 L7.586 4.586 L7.382 4.824 L7.218 5.092 L7.098 5.382 L7.025 5.687 L7 6 L7 14";
const TABLER_OEIL: &str = "M10 12 L10.098 12.618 L10.382 13.176 L10.824 13.618 L11.382 13.902 L12 14 L12.618 13.902 L13.176 13.618 L13.618 13.176 L13.902 12.618 L14 12 L13.902 11.382 L13.618 10.824 L13.176 10.382 L12.618 10.098 L12 10 L11.382 10.098 L10.824 10.382 L10.382 10.824 L10.098 11.382 L10 12 M21 12 C18.6 16 15.6 18 12 18 C8.4 18 5.4 16 3 12 C5.4 8 8.4 6 12 6 C15.6 6 18.6 8 21 12";
const S1P_MAILLAGE: &str = "M3 19.5L12 4L21 19.5Z M7.5 11.75H16.5 M7.5 11.75L12 19.5 M16.5 11.75L12 19.5";
const S1P_RESEAU: &str = "M5.4 17.6L8.9 13.4 M10.1 10.9V5.6 M11.4 12.6L17.6 14.9 M3 17.5H5.6V20.1H3Z M8.8 10.9H11.4V13.5H8.8Z M8.8 3H11.4V5.6H8.8Z M17.6 13.9H20.2V16.5H17.6Z";
const S1P_PROFIL: &str = "M4 20H20V12.5C20 8 16.4 4.5 12 4.5C7.6 4.5 4 8 4 12.5Z M7.5 4.5H11 M13 4.5H16.5 M11 3.5H13V5.5H11Z M5.5 3.5H7.5V5.5H5.5Z M16.5 3.5H18.5V5.5H16.5Z";
// Les arcs des coins arrondis deviennent des segments ; la face pleine, trois
// hachures parallèles à son bord haut.
const ICONOIR_FACE_3D: &str = "M21 7.353V16.647L20.691 17.172L12.291 21.838L11.709 21.838L3.309 17.172L3 16.647V7.353L3.309 6.829L11.709 2.162L12.291 2.162L20.691 6.829Z M3.528 7.294L11.708 11.838L12.291 11.838L20.5 7.278 M12 21V12 M3 10.6L12 15.6 M3 13.4L12 18.4 M3 16.2L11.2 20.7";
const S1P_DISQUETTE: &str = "M5 3.5H16.5L20.5 7.5V19C20.5 19.83 19.83 20.5 19 20.5H5C4.17 20.5 3.5 19.83 3.5 19V5C3.5 4.17 4.17 3.5 5 3.5Z M8 3.5V8C8 8.55 8.45 9 9 9H14.5C15.05 9 15.5 8.55 15.5 8V3.5 M12.75 5.5V7 M7 20.5V14.5C7 13.95 7.45 13.5 8 13.5H16C16.55 13.5 17 13.95 17 14.5V20.5";
const S1P_ABANDONNER: &str = "M8.5 3.5L4 8L8.5 12.5 M4 8H14.5C17.81 8 20.5 10.69 20.5 14C20.5 17.31 17.81 20 14.5 20H9.5";
// Les genres de liaison (4.90) : dev-rust/icons/s1p--ddl-*.svg, trait fin (1,5)
// et trait épais (3) à part
const DDL_PIVOT_FIN: &str = "M13.97 17.91 C12.89 19.9 11.38 20.03 10.23 18.25 C9.09 16.47 8.55 13.17 8.91 10.06 C9.27 6.94 10.43 4.71 11.8 4.51 C13.18 4.32 14.45 6.2 14.97 9.19 M16.57 6.65L14.97 9.19L12.61 7.33";
const DDL_PIVOT_EPAIS: &str = "M3 12H21";
const DDL_PIVOT_GLISSANT: &str = "M12.03 5.42 C13.39 6.58 14.21 9.87 13.95 13.22 C13.7 16.56 12.46 19 11 19 C9.54 19 8.3 16.56 8.05 13.22 C7.79 9.87 8.61 6.58 9.97 5.42 M3 12H21 M18.95 10.4L21 12L18.95 13.6 M5.05 13.6L3 12L5.05 10.4";
const DDL_GLISSIERE: &str = "M4 9H20 M17.95 7.4L20 9L17.95 10.6 M20 15H4 M6.05 16.6L4 15L6.05 13.4";
const DDL_ROTULE_FIN: &str = "M5.11 17.79 C2.3 14.44 2.3 9.56 5.11 6.21 M18.89 6.21 C21.7 9.56 21.7 14.44 18.89 17.79";
const DDL_ROTULE_EPAIS: &str = "M17 12 C17 14.76 14.76 17 12 17 C9.24 17 7 14.76 7 12 C7 9.24 9.24 7 12 7 C14.76 7 17 9.24 17 12Z";
const DDL_SOUDURE_FIN: &str = "M3 12H14.5";
const DDL_SOUDURE_EPAIS: &str = "M18 3.5V20.5";
const S1P_CORBEILLE: &str = "M3.5 6H20.5 M9 6V4.5C9 3.67157 9.67157 3 10.5 3H13.5C14.3284 3 15 3.67157 15 4.5V6 M5.5 6L6.86 19.62C6.94 20.39 7.59 21 8.37 21H15.63C16.41 21 17.06 20.39 17.14 19.62L18.5 6 M10 10.5V16.5 M14 10.5V16.5";

/// L'interrupteur (dev-rust/icons/s1p--interrupteur-gauche.svg, -milieu, -droite) :
/// le corps, et le bouton à gauche, au milieu ou à droite.
const S1P_INTERRUPTEUR: &str = "M7 7H17C19.7614 7 22 9.23858 22 12C22 14.7614 19.7614 17 17 17H7C4.23858 17 2 14.7614 2 12C2 9.23858 4.23858 7 7 7Z";
const S1P_BOUTON_GAUCHE: &str = "M7 15C8.65685 15 10 13.6569 10 12C10 10.3431 8.65685 9 7 9C5.34315 9 4 10.3431 4 12C4 13.6569 5.34315 15 7 15Z";
const S1P_BOUTON_MILIEU: &str = "M12 15C13.6569 15 15 13.6569 15 12C15 10.3431 13.6569 9 12 9C10.3431 9 9 10.3431 9 12C9 13.6569 10.3431 15 12 15Z";
const S1P_BOUTON_DROITE: &str = "M17 15C18.6569 15 20 13.6569 20 12C20 10.3431 18.6569 9 17 9C15.3431 9 14 10.3431 14 12C14 13.6569 15.3431 15 17 15Z";
