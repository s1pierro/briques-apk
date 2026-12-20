//! Le mode Recette : l'arbre CSG de la brique lu comme des recettes, d'après un
//! croquis de l'utilisateur (2026-12-20). Une autre vue du même arbre que le mode
//! Étapes ; pour l'instant, elle ne fait que le montrer.
//!
//! Une recette est une « chose » nommée : une liste de lignes lues de haut en bas,
//! chacune agissant sur le résultat en cours. Une ligne ajoute (+), retire (−) ou
//! garde l'intersection (&) d'une primitive ou d'une autre chose ; une ligne de
//! transformation (déplacer, tourner, mettre à l'échelle) ou de répétition
//! s'applique à tout ce qui la précède. La couronne marque la chose racine.
//!
//! Lecture de l'arbre : une chose suit la branche `a` d'une opération (la base)
//! jusqu'à sa primitive de départ ; chaque opérande `b` devient une ligne, en
//! ligne si c'est une primitive sans transformation, sinon une chose à part. Une
//! étape que plusieurs renvoient devient aussi une chose, montrée une seule fois.

use super::*;

const RECETTE: Id = id("recette");
const LIGNES_RECETTE: Id = id("lignes-recette");

/// Les couleurs des signes du croquis.
const VERT: Color = [0x3C, 0xB4, 0x5A, 255];
const ROUGE: Color = [0xE0, 0x46, 0x46, 255];
const VIOLET: Color = [0xA0, 0x60, 0xE8, 255];
const BLEU: Color = [0x4A, 0x8C, 0xF0, 255];
const ORANGE: Color = [0xF0, 0x8C, 0x1E, 255];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Signe {
    Ajoute,
    Retire,
    Garde,
}

impl Signe {
    fn de(genre: &str) -> Signe {
        match genre {
            "subtract" => Signe::Retire,
            "intersect" => Signe::Garde,
            _ => Signe::Ajoute,
        }
    }
    fn texte(self) -> &'static str {
        match self {
            Signe::Ajoute => "+",
            Signe::Retire => "−",
            Signe::Garde => "&",
        }
    }
    fn couleur(self) -> Color {
        match self {
            Signe::Ajoute => VERT,
            Signe::Retire => ROUGE,
            Signe::Garde => VIOLET,
        }
    }
    fn icone(self) -> Icon {
        match self {
            Signe::Ajoute => Icon::SignePlus,
            Signe::Retire => Icon::SigneMoins,
            Signe::Garde => Icon::SigneEt,
        }
    }
}

/// Une ligne d'une recette ; `etape` : l'étape de l'arbre qu'elle montre.
#[derive(Clone, Debug)]
pub(super) enum Ligne {
    Primitive { signe: Signe, etape: usize },
    Chose { signe: Signe, chose: usize, etape: usize },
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
}

pub(super) struct Chose {
    /// L'étape dont elle est le résultat.
    pub etape: usize,
    pub lignes: Vec<Ligne>,
    pub racine: bool,
}

/// Les recettes d'un arbre, les choses utilisées avant celles qui les utilisent (la
/// racine en dernier), et le nombre d'étapes hors de l'arbre.
pub(super) fn recettes(a: &Arbre) -> (Vec<Chose>, usize) {
    struct Lecture<'a> {
        a: &'a Arbre,
        rang: HashMap<&'a str, usize>,
        renvoyee: Vec<usize>,
        choses: Vec<Chose>,
        chose_de: HashMap<usize, usize>,
        en_cours: Vec<bool>,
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
            self.choses.push(Chose { etape: i, lignes, racine: false });
            let c = self.choses.len() - 1;
            self.chose_de.insert(i, c);
            c
        }
        /// Les lignes qui produisent le résultat de l'étape `i`.
        fn derouler(&mut self, i: usize, lignes: &mut Vec<Ligne>) {
            // Un arbre bouclé (fichier abîmé) : l'étape est montrée telle quelle
            if std::mem::replace(&mut self.en_cours[i], true) {
                lignes.push(Ligne::Primitive { signe: Signe::Ajoute, etape: i });
                return;
            }
            let a = self.a;
            let e = &a.etapes[i];
            match e.genre.as_str() {
                "union" | "subtract" | "intersect" => {
                    if let Some(x) = self.renvoi(i, "a") {
                        self.base(x, lignes);
                    }
                    if let Some(x) = self.renvoi(i, "b") {
                        let s = Signe::de(&e.genre);
                        self.operande(s, x, lignes);
                    }
                }
                "repeat" => {
                    if let Some(x) = self.renvoi(i, "src") {
                        self.base(x, lignes);
                    }
                    lignes.push(Ligne::Repetition { etape: i });
                }
                _ => lignes.push(Ligne::Primitive { signe: Signe::Ajoute, etape: i }),
            }
            for (genre, v, neutre) in [(0, e.translation, 0.0), (1, e.rotation, 0.0), (2, e.echelle, 1.0)] {
                if v != [neutre; 3] {
                    lignes.push(Ligne::Transformation { genre, valeurs: v, etape: i });
                }
            }
            self.en_cours[i] = false;
        }
        /// Le départ d'une recette : déroulé sur place, sauf s'il sert ailleurs.
        fn base(&mut self, x: usize, lignes: &mut Vec<Ligne>) {
            if self.renvoyee[x] > 1 {
                let c = self.chose(x);
                lignes.push(Ligne::Chose { signe: Signe::Ajoute, chose: c, etape: x });
            } else {
                self.derouler(x, lignes);
            }
        }
        /// Un opérande : une primitive sans transformation reste sur la ligne.
        fn operande(&mut self, s: Signe, x: usize, lignes: &mut Vec<Ligne>) {
            let a = self.a;
            let e = &a.etapes[x];
            if e.renvois.is_empty() && !transformee(e) && self.renvoyee[x] <= 1 {
                lignes.push(Ligne::Primitive { signe: s, etape: x });
            } else {
                let c = self.chose(x);
                lignes.push(Ligne::Chose { signe: s, chose: c, etape: x });
            }
        }
    }
    let n = a.etapes.len();
    let rang: HashMap<&str, usize> = a.etapes.iter().enumerate().map(|(i, e)| (e.id.as_str(), i)).collect();
    // Ce que la racine atteint, et combien de fois chaque étape y est renvoyée
    let mut atteinte = vec![false; n];
    let mut renvoyee = vec![0usize; n];
    let racine = rang.get(a.racine.as_str()).copied();
    let mut pile: Vec<usize> = racine.into_iter().collect();
    while let Some(i) = pile.pop() {
        if std::mem::replace(&mut atteinte[i], true) {
            continue;
        }
        for (_, r) in &a.etapes[i].renvois {
            if let Some(&j) = rang.get(r.as_str()) {
                renvoyee[j] += 1;
                pile.push(j);
            }
        }
    }
    let hors = atteinte.iter().filter(|x| !**x).count();
    let mut l = Lecture { a, rang, renvoyee, choses: Vec::new(), chose_de: HashMap::new(), en_cours: vec![false; n] };
    if let Some(r) = racine {
        let c = l.chose(r);
        l.choses[c].racine = true;
    }
    (l.choses, hors)
}

fn nom(e: &Etape) -> String {
    if e.nom.is_empty() { e.id.clone() } else { e.nom.clone() }
}

/// Le libellé et la ligne de valeurs d'une ligne de recette.
fn textes(a: &Arbre, choses: &[Chose], l: &Ligne) -> (String, String) {
    match l {
        Ligne::Primitive { etape, .. } => {
            let e = &a.etapes[*etape];
            (nom(e), resume_etape(e))
        }
        Ligne::Chose { chose, .. } => {
            let e = &a.etapes[choses[*chose].etape];
            (nom(e), format!("chose · {} ligne{}", choses[*chose].lignes.len(), if choses[*chose].lignes.len() > 1 { "s" } else { "" }))
        }
        Ligne::Transformation { genre, valeurs, .. } => {
            let deg = if *genre == 1 { "°" } else { "" };
            let v = (0..3).map(|k| format!("{} {}{deg}", ["x", "y", "z"][k], fr(valeurs[k]))).collect::<Vec<_>>().join(" · ");
            (["transl.", "rot.", "éch."][*genre].to_string(), v)
        }
        Ligne::Repetition { etape } => ("répéter".to_string(), resume_etape(&a.etapes[*etape])),
    }
}

fn signe_de(l: &Ligne) -> (Icon, Color, &'static str) {
    match l {
        Ligne::Primitive { signe, .. } | Ligne::Chose { signe, .. } => (signe.icone(), signe.couleur(), signe.texte()),
        Ligne::Transformation { genre, .. } => ([Icon::Deplacer, Icon::Tourner, Icon::Echelle][*genre], BLEU, ""),
        Ligne::Repetition { .. } => (Icon::Repeter, BLEU, ""),
    }
}

impl App {
    /// Le mode Recette d'une cellule : les choses de la brique en colonnes, la
    /// racine en dernier ; toucher une ligne choisit son étape (comme dans Étapes).
    pub(super) fn contenu_recette(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let Some(vi) = self.cellules.get(&f).map(|c| c.verse) else { return };
        let mut b = cx.body(sub_id(RECETTE, f as usize), r, &self.scrolls);
        let v = &self.verses[vi];
        let Some(a) = v.edition.as_ref().and_then(|e| e.brique.csg.as_ref().map(|a| (e, a))) else {
            cx.section(&mut b, "RECETTE");
            cx.note(&mut b, "La recette montre l'arbre CSG d'un verse d'une seule brique : choisis-en une dans le panneau Briques.");
            cx.body_end(b, &mut self.scrolls);
            return;
        };
        let (e, a) = a;
        let (choses, hors) = recettes(a);
        cx.section(&mut b, &format!("RECETTE · {}", e.brique.nom.to_uppercase()));
        let mut note = format!("{} chose{} ; la couronne marque la racine.", choses.len(), if choses.len() > 1 { "s" } else { "" });
        if hors > 0 {
            note += &format!(" {hors} étape{} hors de l'arbre (voir Étapes).", if hors > 1 { "s" } else { "" });
        }
        cx.note(&mut b, &note);
        let (dp, col) = (cx.dp, cx.couleurs());
        let choisie = e.choisie.as_deref().and_then(|id| a.etapes.iter().position(|x| x.id == id));
        // Les colonnes : autant que la largeur en permet, de 240 dp au moins
        let ecart = 14.0 * dp;
        let ncol = (((b.w + ecart) / (240.0 * dp + ecart)).floor() as usize).clamp(1, choses.len().max(1));
        let lc = (b.w - ecart * (ncol as f32 - 1.0)) / ncol as f32;
        let (h_titre, h_ligne) = (40.0 * dp, 46.0 * dp);
        let hauteur = |c: &Chose| h_titre + h_ligne * c.lignes.len() as f32 + 10.0 * dp;
        let mut choix: Option<Option<String>> = None;
        let y0 = b.y + 8.0 * dp;
        let mut y_rangee = y0;
        for (debut, rangee) in choses.chunks(ncol).enumerate().map(|(k, x)| (k * ncol, x)) {
            let h_rangee = rangee.iter().map(hauteur).fold(0.0, f32::max);
            for (k, c) in rangee.iter().enumerate() {
                let n = debut + k;
                let x = b.x + k as f32 * (lc + ecart);
                let mut y = y_rangee;
                // Le titre, souligné d'orange ; la couronne pour la racine
                let titre = Rect::new(x, y, lc, h_titre);
                let et = &a.etapes[c.etape];
                if choisie == Some(c.etape) {
                    cx.dl.rrect(titre.inset(1.0 * dp), 6.0 * dp, [col.accent[0], col.accent[1], col.accent[2], 60]);
                }
                let place = lc - if c.racine { 40.0 * dp } else { 12.0 * dp };
                let t = cx.raccourcir(&nom(et), 17.0, place);
                cx.text_at(x + 6.0 * dp, y + 17.0 * dp, &t, 17.0, col.texte);
                let w_titre = (cx.measure(&t, 17.0) + 12.0 * dp).min(lc);
                cx.dl.line([x + 2.0 * dp, y + 33.0 * dp], [x + w_titre, y + 33.0 * dp], 3.0 * dp, ORANGE);
                if c.racine {
                    cx.icon(Rect::new(x + w_titre + 4.0 * dp, y + 4.0 * dp, 28.0 * dp, 28.0 * dp), Icon::Couronne, ORANGE);
                }
                if r.contains(titre.cx(), titre.y + titre.h / 2.0) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + 999), titre, Some(sub_id(RECETTE, f as usize))) {
                    choix = Some(if choisie == Some(c.etape) { None } else { Some(et.id.clone()) });
                }
                y += h_titre;
                // Le trait orange de la chose, puis ses lignes
                cx.dl.line([x + 5.0 * dp, y], [x + 5.0 * dp, y + h_ligne * c.lignes.len() as f32 - 4.0 * dp], 3.0 * dp, ORANGE);
                for (j, l) in c.lignes.iter().enumerate() {
                    let rect = Rect::new(x + 12.0 * dp, y, lc - 12.0 * dp, h_ligne);
                    if choisie == Some(l.etape()) {
                        cx.dl.rrect(rect.inset(1.0 * dp), 6.0 * dp, [col.accent[0], col.accent[1], col.accent[2], 60]);
                    }
                    let (libelle, valeurs) = textes(a, &choses, l);
                    let (icone, couleur, _) = signe_de(l);
                    let w_txt = rect.w - 44.0 * dp;
                    let t = cx.raccourcir(&libelle, 15.0, w_txt);
                    cx.text_at(rect.x + 4.0 * dp, y + 13.0 * dp, &t, 15.0, col.texte);
                    let t = cx.raccourcir(&valeurs, 11.5, w_txt);
                    cx.text_at(rect.x + 4.0 * dp, y + 30.0 * dp, &t, 11.5, col.pale);
                    cx.dl.line([rect.x + 2.0 * dp, y + 40.0 * dp], [rect.x + w_txt, y + 40.0 * dp], 2.5 * dp, couleur);
                    cx.icon(Rect::new(rect.right() - 34.0 * dp, y + 8.0 * dp, 28.0 * dp, 28.0 * dp), icone, couleur);
                    if r.contains(rect.cx(), rect.y + rect.h / 2.0) && cx.ui.click(sub_id(LIGNES_RECETTE, f as usize * 100_000 + n * 1000 + j), rect, Some(sub_id(RECETTE, f as usize))) {
                        let id = a.etapes[l.etape()].id.clone();
                        choix = Some(if choisie == Some(l.etape()) { None } else { Some(id) });
                    }
                    y += h_ligne;
                }
            }
            y_rangee += h_rangee + ecart;
        }
        b.y = y_rangee;
        cx.body_end(b, &mut self.scrolls);
        if let Some(c) = choix {
            self.active = f;
            if let Some(e) = self.verses[vi].edition.as_mut() {
                e.choisie = c;
            }
            self.structure = None;
        }
    }

    /// Pour le pilote : les recettes de la brique de la cellule active.
    pub(super) fn decrire_recette(&self) -> Result<String, String> {
        let v = self.verse_de(self.active).ok_or("pas de cellule active")?;
        let e = v.edition.as_ref().ok_or("pas de copie de travail dans le verse de la cellule active (mode Modeleur, Étapes ou Recette)")?;
        let a = e.brique.csg.as_ref().ok_or("pas d'arbre CSG")?;
        let (choses, hors) = recettes(a);
        let mut s = format!("recette de {} : {} choses, {hors} étapes hors de l'arbre\n", e.brique.nom, choses.len());
        for (n, c) in choses.iter().enumerate() {
            let et = &a.etapes[c.etape];
            s += &format!("chose {} : {}{} ({})\n", n + 1, nom(et), if c.racine { " [racine]" } else { "" }, et.id);
            for l in &c.lignes {
                let (libelle, valeurs) = textes(a, &choses, l);
                let (_, _, signe) = signe_de(l);
                let choisie = if e.choisie.as_deref() == Some(a.etapes[l.etape()].id.as_str()) { " (choisie)" } else { "" };
                let signe = if signe.is_empty() { String::new() } else { format!("{signe} ") };
                s += &format!("  {signe}{libelle} : {valeurs}{choisie}\n");
            }
        }
        Ok(s)
    }
}
