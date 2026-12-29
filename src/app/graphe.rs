//! Le graphe des classes d'équivalence d'un assemblage, calculé quand une cellule
//! Assembleur de son verse est verrouillée, et le mode Graphe qui le présente.
//!
//! Comme rBang (AsmVerse.computeComponents) : une jonction (deux slots qui
//! coïncident par une liaison de la méca, ou sur un même axe de glissière, dans
//! sa course) est rigide si sa liaison n'a aucun
//! degré de liberté de simulation ; les briques reliées par des jonctions rigides
//! forment une classe d'équivalence. Les autres jonctions entre deux classes sont
//! les liaisons cinématiques, arêtes du graphe ; celles d'une même liaison entre
//! les deux mêmes classes, coaxiales, n'en font qu'une (signalée « ×n »).
//!
//! Le bâti (3.90) : la classe qui ne bouge jamais quand le mécanisme joue. Celle
//! d'une instance choisie (« Prendre pour bâti », au bas de la classe touchée ;
//! gardé dans la construction), sinon la plus encombrante (3.90.1 : la somme des
//! volumes des boîtes de ses briques ; un cadre l'emporte sur une roue faite d'une
//! jante et d'un pneu).
//!
//! La mobilité, de Grübler généralisée : M = 6(n − c − l) + Σf, n classes, c
//! composantes connexes du graphe, l liaisons, f leurs degrés de liberté. Elle
//! suppose 6 contraintes indépendantes par boucle ; une boucle plane n'en a que
//! 3. La mobilité réelle (4.40) compte le rang des contraintes : chaque liaison
//! dit que le torseur cinématique de sa classe b est celui de sa classe a plus
//! une combinaison de ses axes (torseurs dans le monde, à la pose actuelle) ;
//! les inconnues sont les torseurs des classes (une par composante tenue fixe)
//! et les vitesses des liaisons ; M = inconnues − rang, et 6l − rang contraintes
//! sont redondantes.

use super::*;

const NOEUDS: Id = id("noeuds-graphe");
/// Deux jonctions sont coaxiales si leurs axes sont parallèles et leurs pivots sur
/// une même droite, à cette distance près.
const COAXIAL: f64 = 0.1;

/// Les couleurs des classes, tour à tour.
pub(super) const COULEURS: [[u8; 3]; 8] = [[0xE0, 0x6C, 0x4F], [0x4F, 0x9D, 0xE0], [0x5C, 0xC0, 0x6A], [0xE0, 0xB0, 0x40], [0xA0, 0x6C, 0xE0], [0x40, 0xC0, 0xC0], [0xE0, 0x60, 0xA8], [0x9A, 0xA0, 0x50]];

#[derive(Clone, Debug)]
pub struct Graphe {
    /// La construction dont il est tiré.
    pub construction: String,
    /// Chaque classe : les rangs d'instance de ses briques.
    pub classes: Vec<Vec<usize>>,
    pub aretes: Vec<Arete>,
    /// La disposition des classes, dans [-1, 1]².
    pub positions: Vec<[f32; 2]>,
    /// Les composantes connexes du graphe.
    pub composantes: usize,
    /// La mobilité réelle et le nombre de contraintes redondantes (4.40).
    pub reelle: (i64, i64),
}

#[derive(Clone, Debug)]
pub struct Arete {
    pub a: usize,
    pub b: usize,
    pub liaison: String,
    /// La première de ses jonctions : de chaque côté, le rang d'instance de la
    /// brique et son slot (`bout_a` dans la classe `a`).
    pub bout_a: (usize, String),
    pub bout_b: (usize, String),
    /// Pivot, glissière, pivot glissant, rotule.
    pub genre: String,
    /// Ses degrés de liberté.
    pub f: u32,
    /// Les jonctions coaxiales regroupées.
    pub n: usize,
    /// Les torseurs de ses degrés de liberté dans le monde (ω, v à l'origine).
    pub torseurs: Vec<[f64; 6]>,
    /// Le pivot de sa première jonction et le repère où ses degrés de liberté
    /// sont donnés (celui du slot), dans le monde : l'os de l'export GLB (6.20).
    pub pivot: [f64; 3],
    pub repere: crate::slots::Quat,
}

impl Graphe {
    /// (n, c, l, Σf, M).
    pub fn mobilite(&self) -> (usize, usize, usize, u32, i64) {
        let (n, c, l) = (self.classes.len(), self.composantes, self.aretes.len());
        let f: u32 = self.aretes.iter().map(|a| a.f).sum();
        (n, c, l, f, 6 * (n as i64 - c as i64 - l as i64) + f as i64)
    }
}

/// Le rang d'une matrice (lignes), par élimination de Gauss à pivot total.
fn rang(mut m: Vec<Vec<f64>>) -> usize {
    let echelle = m.iter().flatten().fold(0.0f64, |a, x| a.max(x.abs())).max(1e-12);
    let tol = 1e-7 * echelle;
    let cols = m.first().map_or(0, |l| l.len());
    let mut r = 0;
    for c in 0..cols {
        let Some(p) = (r..m.len()).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs())) else { break };
        if m[p][c].abs() <= tol {
            continue;
        }
        m.swap(r, p);
        let pivot = m[r].clone();
        for (i, ligne) in m.iter_mut().enumerate() {
            if i != r && ligne[c] != 0.0 {
                let k = ligne[c] / pivot[c];
                for (x, y) in ligne.iter_mut().zip(&pivot) {
                    *x -= k * y;
                }
            }
        }
        r += 1;
        if r == m.len() {
            break;
        }
    }
    r
}

/// La mobilité réelle de liaisons (a, b, torseurs) entre `n` classes en `c`
/// composantes (leurs représentants `fixes` tenus immobiles) : (M, redondantes).
fn mobilite_reelle(n: usize, fixes: &[usize], aretes: &[(usize, usize, &[[f64; 6]])]) -> (i64, i64) {
    let libres: Vec<usize> = (0..n).filter(|i| !fixes.contains(i)).collect();
    let col = |classe: usize| libres.iter().position(|x| *x == classe).map(|k| 6 * k);
    let f: usize = aretes.iter().map(|e| e.2.len()).sum();
    let inconnues = 6 * libres.len() + f;
    let mut lignes = Vec::new();
    let mut q = 6 * libres.len();
    for (a, b, t) in aretes {
        for k in 0..6 {
            let mut l = vec![0.0; inconnues];
            if let Some(c) = col(*b) {
                l[c + k] += 1.0;
            }
            if let Some(c) = col(*a) {
                l[c + k] -= 1.0;
            }
            for (j, x) in t.iter().enumerate() {
                l[q + j] = -x[k];
            }
            lignes.push(l);
        }
        q += t.len();
    }
    let r = if lignes.is_empty() || inconnues == 0 { 0 } else { rang(lignes) };
    (inconnues as i64 - r as i64, 6 * aretes.len() as i64 - r as i64)
}

/// Les torseurs dans le monde des degrés de liberté `ddl` d'une liaison dont le
/// pivot est en `p`, tourné de `q` (un axe et son opposé comptés une fois).
fn torseurs(ddl: &[Ddl], p: V, q: crate::slots::Quat) -> Vec<[f64; 6]> {
    let mut vus: Vec<(String, V)> = Vec::new();
    for d in ddl {
        let a = d.axe.map(|x| x as f64);
        let l = longueur(a);
        let a = if l < 1e-9 { [0.0, 0.0, 1.0] } else { a.map(|x| x / l) };
        if !vus.iter().any(|(g, b)| *g == d.genre && scal(a, *b).abs() > 0.999) {
            vus.push((d.genre.clone(), a));
        }
    }
    // Une rotation d'axe u passant par p : ω = u, v à l'origine = p × u
    let tourne = |u: V| [u[0], u[1], u[2], p[1] * u[2] - p[2] * u[1], p[2] * u[0] - p[0] * u[2], p[0] * u[1] - p[1] * u[0]];
    let glisse = |u: V| [0.0, 0.0, 0.0, u[0], u[1], u[2]];
    let mut t = Vec::new();
    for (g, a) in vus {
        let u = slots::tourner(q, a);
        match g.as_str() {
            "rotation" => t.push(tourne(u)),
            "translation" => t.push(glisse(u)),
            "cylindrical" => {
                t.push(tourne(u));
                t.push(glisse(u));
            }
            "ball" => {
                for e in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                    t.push(tourne(e));
                }
            }
            // Un cardan (7.20) : les deux axes du croisillon, perpendiculaires à l'arbre
            "cardan" => {
                let (x, y) = slots::axes_cardan(a);
                t.push(tourne(slots::tourner(q, x)));
                t.push(tourne(slots::tourner(q, y)));
            }
            _ => {}
        }
    }
    t
}

type V = [f64; 3];

fn sous(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scal(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn longueur(a: V) -> f64 {
    scal(a, a).sqrt()
}

/// Les degrés de liberté de simulation d'une liaison, sans compter deux fois un
/// axe et son opposé : (nombre, genre, premier axe).
fn jeu(ddl: &[Ddl]) -> (u32, String, Option<V>) {
    let mut vus: Vec<(String, V)> = Vec::new();
    for d in ddl {
        let a = d.axe.map(|x| x as f64);
        let l = longueur(a);
        let a = if l < 1e-9 { [0.0, 0.0, 1.0] } else { a.map(|x| x / l) };
        if !vus.iter().any(|(g, b)| *g == d.genre && scal(a, *b).abs() > 0.999) {
            vus.push((d.genre.clone(), a));
        }
    }
    let f = vus
        .iter()
        .map(|(g, _)| match g.as_str() {
            "rotation" | "translation" => 1,
            "cylindrical" => 2,
            "ball" => 3,
            "cardan" => 2,
            _ => 0,
        })
        .sum();
    let noms: Vec<&str> = vus
        .iter()
        .map(|(g, _)| match g.as_str() {
            "rotation" => "pivot",
            "translation" => "glissière",
            "cylindrical" => "pivot glissant",
            "ball" => "rotule",
            "cardan" => "cardan",
            _ => "?",
        })
        .collect();
    let genre = noms.join(" + ");
    let mut lettres = genre.chars();
    let genre = lettres.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + lettres.as_str());
    (f, genre, vus.iter().find(|(g, _)| g != "ball" && g != "cardan").map(|(_, a)| *a))
}

/// La disposition des classes, par forces (Fruchterman-Reingold), depuis un
/// cercle : déterministe.
fn disposer(n: usize, aretes: &[(usize, usize)]) -> Vec<[f32; 2]> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![[0.0, 0.0]];
    }
    let mut p: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            [t.cos(), t.sin()]
        })
        .collect();
    let k = (4.0 / n as f32).sqrt();
    let mut temp = 0.2f32;
    for _ in 0..300 {
        let mut d = vec![[0.0f32; 2]; n];
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    let (dx, dy) = (p[i][0] - p[j][0], p[i][1] - p[j][1]);
                    let l = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let f = k * k / l;
                    d[i][0] += dx / l * f;
                    d[i][1] += dy / l * f;
                }
            }
        }
        for &(a, b) in aretes {
            let (dx, dy) = (p[a][0] - p[b][0], p[a][1] - p[b][1]);
            let l = (dx * dx + dy * dy).sqrt().max(1e-3);
            let f = l * l / k;
            d[a][0] -= dx / l * f;
            d[a][1] -= dy / l * f;
            d[b][0] += dx / l * f;
            d[b][1] += dy / l * f;
        }
        for i in 0..n {
            let l = (d[i][0] * d[i][0] + d[i][1] * d[i][1]).sqrt().max(1e-6);
            let s = l.min(temp) / l;
            p[i][0] += d[i][0] * s;
            p[i][1] += d[i][1] * s;
        }
        temp *= 0.985;
    }
    // Ramenée dans [-1, 1]²
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in &p {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let e = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6) / 2.0;
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    p.iter().map(|q| [(q[0] - c[0]) / e, (q[1] - c[1]) / e]).collect()
}

/// La disposition `p` (dans [-1, 1]²) à l'écran, dans `zone` moins ses `marges` :
/// tournée pour que son grand axe suive le grand côté de la zone, puis agrandie
/// jusqu'à la remplir, chaque axe au plus trois fois plus que l'autre (un graphe
/// presque rond garde ainsi toute la largeur d'une zone basse), et zoomée de `z`
/// autour du centre.
fn cadrer(p: &[[f32; 2]], zone: Rect, marges: [f32; 2], z: f32) -> Vec<[f32; 2]> {
    let n = p.len().max(1) as f32;
    let m = [p.iter().map(|q| q[0]).sum::<f32>() / n, p.iter().map(|q| q[1]).sum::<f32>() / n];
    // Le grand axe : l'angle de la covariance
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for q in p {
        let (x, y) = (q[0] - m[0], q[1] - m[1]);
        sxx += x * x;
        syy += y * y;
        sxy += x * y;
    }
    let axe = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let voulu = if zone.h > zone.w { std::f32::consts::FRAC_PI_2 } else { 0.0 };
    let (s, c) = (voulu - axe).sin_cos();
    let t: Vec<[f32; 2]> = p.iter().map(|q| {
        let (x, y) = (q[0] - m[0], q[1] - m[1]);
        [x * c - y * s, x * s + y * c]
    }).collect();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in &t {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let libre = [(zone.w - 2.0 * marges[0]).max(1.0), (zone.h - 2.0 * marges[1]).max(1.0)];
    // L'échelle que permet chaque côté (un côté sans étendue ne limite pas)
    let permis: Vec<f32> = (0..2).map(|k| if hi[k] - lo[k] > 1e-3 { libre[k] / (hi[k] - lo[k]) } else { f32::MAX }).collect();
    let m = permis[0].min(permis[1]);
    let m = if m == f32::MAX { 0.0 } else { m };
    let e = [permis[0].min(3.0 * m) * z, permis[1].min(3.0 * m) * z];
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    t.iter().map(|q| [zone.cx() + (q[0] - centre[0]) * e[0], zone.y + zone.h / 2.0 + (q[1] - centre[1]) * e[1]]).collect()
}

/// Écarte les pavés (centres `p`, tailles `tailles`) qui se touchent, d'au moins
/// `jeu` : chaque paire qui se chevauche est séparée à parts égales selon l'axe où
/// le déplacement compte le moins rapporté à la place (`demi`) : dans une zone
/// basse, les pavés s'écartent en largeur. D'abord dans le rectangle de centre `centre`
/// et de demi-côtés `demi` ; si la place y manque, ensuite sans limite (le
/// glisser de la cellule fait voir le reste).
fn ecarter(p: &mut [[f32; 2]], tailles: &[[f32; 2]], centre: [f32; 2], demi: [f32; 2], jeu: f32) {
    let n = p.len();
    for borne in [true, false] {
        for _ in 0..200 {
            let mut bouge = false;
            for i in 0..n {
                for j in i + 1..n {
                    let (dx, dy) = (p[j][0] - p[i][0], p[j][1] - p[i][1]);
                    let ox = (tailles[i][0] + tailles[j][0]) / 2.0 + jeu - dx.abs();
                    let oy = (tailles[i][1] + tailles[j][1]) / 2.0 + jeu - dy.abs();
                    if ox <= 0.0 || oy <= 0.0 {
                        continue;
                    }
                    bouge = true;
                    // Le sens : celui qui les sépare déjà, sinon l'ordre des rangs
                    let sens = |d: f32| if d.abs() > 1e-3 { d.signum() } else { 1.0 };
                    if ox / demi[0].max(1.0) <= oy / demi[1].max(1.0) {
                        let s = sens(dx) * (ox / 2.0 + 0.01);
                        p[i][0] -= s;
                        p[j][0] += s;
                    } else {
                        let s = sens(dy) * (oy / 2.0 + 0.01);
                        p[i][1] -= s;
                        p[j][1] += s;
                    }
                }
            }
            if borne {
                for (q, t) in p.iter_mut().zip(tailles) {
                    for k in 0..2 {
                        let h = (demi[k] - t[k] / 2.0 - jeu / 2.0).max(0.0);
                        q[k] = q[k].clamp(centre[k] - h, centre[k] + h);
                    }
                }
            }
            if !bouge {
                return;
            }
        }
    }
}

fn racine(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

impl App {
    /// Le graphe du verse `vi`, si toutes ses briques sont prêtes.
    fn calculer_graphe(&self, vi: usize) -> Option<Graphe> {
        let v = self.verses.get(vi)?;
        let k = &v.assemblage;
        let pieces = self.pieces(v);
        let attendues = k.instances.len();
        if pieces.len() != attendues || pieces.is_empty() {
            return None;
        }
        let slots: Vec<_> = pieces.iter().map(|p| p.slots()).collect();
        let portee = self.portee();
        // Les jonctions : (i, j, liaison, slot de i, slot de j, pivot, rotation du pivot)
        let mut jonctions = Vec::new();
        for i in 0..pieces.len() {
            for j in i + 1..pieces.len() {
                for (ia, ta, (pa, qa)) in &slots[i] {
                    for (ib, tb, (pb, qb)) in &slots[j] {
                        if longueur(sous(*pa, *pb)) < portee {
                            if let Some(l) = self.liaison_entre(ta, tb).filter(|l| assembleur::jointes(l, ta, (*pa, *qa), tb, (*pb, *qb))) {
                                jonctions.push((i, j, l, ia.clone(), ib.clone(), *pb, *qb));
                            }
                        }
                    }
                }
            }
        }
        // Les classes : réunies par les jonctions rigides
        let mut parent: Vec<usize> = (0..pieces.len()).collect();
        for (i, j, l, _, _, _, _) in &jonctions {
            if l.ddl.is_empty() {
                let (a, b) = (racine(&mut parent, *i), racine(&mut parent, *j));
                parent[a] = b;
            }
        }
        let mut rang: HashMap<usize, usize> = HashMap::new();
        let mut classes: Vec<Vec<usize>> = Vec::new();
        let mut classe_de = vec![0; pieces.len()];
        for (i, p) in pieces.iter().enumerate() {
            let r = racine(&mut parent, i);
            let c = *rang.entry(r).or_insert_with(|| {
                classes.push(Vec::new());
                classes.len() - 1
            });
            classe_de[i] = c;
            classes[c].push(p.inst.unwrap_or(0));
        }
        // Les liaisons cinématiques entre classes, les coaxiales regroupées
        let mut aretes: Vec<(Arete, Option<(V, V)>)> = Vec::new();
        for (i, j, l, si, sj, pivot, q) in &jonctions {
            let (a, b) = (classe_de[*i], classe_de[*j]);
            let (bi, bj) = ((pieces[*i].inst.unwrap_or(0), si.clone()), (pieces[*j].inst.unwrap_or(0), sj.clone()));
            let (bout_a, bout_b) = if a < b { (bi, bj) } else { (bj, bi) };
            if l.ddl.is_empty() || a == b {
                continue;
            }
            let (f, genre, axe) = jeu(&l.ddl);
            let droite = axe.map(|x| (*pivot, slots::tourner(*q, x)));
            let (a, b) = (a.min(b), a.max(b));
            let meme = aretes.iter_mut().find(|(e, d)| {
                e.a == a
                    && e.b == b
                    && e.liaison == l.nom
                    && match (d, droite) {
                        (Some((p0, u)), Some((p1, w))) => {
                            let d = sous(p1, *p0);
                            scal(*u, w).abs() > 0.999 && longueur(sous(d, u.map(|x| x * scal(d, *u)))) < COAXIAL
                        }
                        (None, None) => true,
                        _ => false,
                    }
            });
            match meme {
                Some((e, _)) => e.n += 1,
                None => aretes.push((Arete { a, b, liaison: l.nom.clone(), bout_a, bout_b, genre, f, n: 1, torseurs: torseurs(&l.ddl, *pivot, *q), pivot: *pivot, repere: *q }, droite)),
            }
        }
        let aretes: Vec<Arete> = aretes.into_iter().map(|(e, _)| e).collect();
        // Les composantes connexes du graphe
        let mut p: Vec<usize> = (0..classes.len()).collect();
        for e in &aretes {
            let (x, y) = (racine(&mut p, e.a), racine(&mut p, e.b));
            p[x] = y;
        }
        let fixes: Vec<usize> = (0..classes.len()).filter(|&i| racine(&mut p, i) == i).collect();
        let composantes = fixes.len();
        let reelle = mobilite_reelle(classes.len(), &fixes, &aretes.iter().map(|e| (e.a, e.b, e.torseurs.as_slice())).collect::<Vec<_>>());
        let positions = disposer(classes.len(), &aretes.iter().map(|e| (e.a, e.b)).collect::<Vec<_>>());
        let id = if k.id.is_empty() { "assemblage libre".to_string() } else { k.id.clone() };
        Some(Graphe { construction: id, classes, aretes, positions, composantes, reelle })
    }

    /// Calcule le graphe des verses qu'une cellule Assembleur verrouillée montre
    /// (dès que leurs briques sont prêtes), et l'oublie au déverrouillage.
    pub(super) fn suivre_graphes(&mut self) {
        for vi in 0..self.verses.len() {
            let verrouille = self.cellules.iter().any(|(f, c)| c.verse == vi && self.verrouillee(*f));
            match (verrouille, self.verses[vi].graphe.is_some()) {
                (true, false) => {
                    if let Some(g) = self.calculer_graphe(vi) {
                        self.verses[vi].graphe = Some(Arc::new(g));
                    }
                }
                (false, true) => {
                    self.verses[vi].graphe = None;
                    self.classe_choisie.remove(&vi);
                    self.liaison_choisie.remove(&vi);
                }
                _ => {}
            }
        }
    }

    /// Le bâti du verse `vi` : sa classe, et vrai s'il a été choisi. La classe de
    /// l'instance choisie, sinon la plus encombrante (la première à égalité).
    pub(super) fn bati(&self, vi: usize) -> Option<(usize, bool)> {
        let v = self.verses.get(vi)?;
        let g = v.graphe.as_ref()?;
        let k = &v.assemblage;
        if !k.bati.is_empty() {
            let choisie = k.instances.iter().position(|x| x.id == k.bati).and_then(|i| g.classes.iter().position(|c| c.contains(&i)));
            if let Some(c) = choisie {
                return Some((c, true));
            }
        }
        let pieces = self.pieces(v);
        let volume = |i: usize| pieces.iter().find(|p| p.inst == Some(i)).map_or(0.0, |p| (0..3).map(|k| (p.m.max[k] - p.m.min[k]).max(0.0) as f64).product::<f64>());
        let encombrement: Vec<f64> = g.classes.iter().map(|c| c.iter().map(|i| volume(*i)).sum()).collect();
        (0..g.classes.len()).max_by(|a, b| encombrement[*a].total_cmp(&encombrement[*b]).then(b.cmp(a))).map(|c| (c, false))
    }

    /// Prend la classe `c` du verse `vi` pour bâti (rien : le bâti automatique) ;
    /// l'assemblage devient un brouillon.
    pub(super) fn choisir_bati(&mut self, vi: usize, c: Option<usize>) -> Result<String, String> {
        let g = self.verses.get(vi).and_then(|v| v.graphe.clone()).ok_or("pas de graphe : verrouiller une cellule Assembleur du verse")?;
        let id = match c {
            Some(c) => {
                let i = *g.classes.get(c).and_then(|x| x.first()).ok_or(format!("pas de classe {}", c + 1))?;
                self.verses[vi].assemblage.instances.get(i).map(|x| x.id.clone()).ok_or("instance introuvable")?
            }
            None => String::new(),
        };
        if self.verses[vi].assemblage.bati == id {
            return Ok("Le bâti est déjà celui-là.".into());
        }
        self.brouillon_mut(vi)?.bati = id;
        self.ecrire_brouillon(vi)?;
        let (b, choisi) = self.bati(vi).ok_or("pas de bâti")?;
        Ok(format!("Bâti : classe {}{}.", b + 1, if choisi { "" } else { " (automatique : la plus grande)" }))
    }

    /// La classe choisie du verse `vi` : les rangs d'instance de ses briques.
    pub(super) fn instances_choisies(&self, vi: usize) -> Option<&[usize]> {
        let g = self.verses.get(vi)?.graphe.as_ref()?;
        g.classes.get(*self.classe_choisie.get(&vi)?).map(|c| c.as_slice())
    }

    /// Les briques d'une classe, par nom : « ×2 brique technic 1x1 ».
    pub(super) fn briques_de(&self, vi: usize, classe: &[usize]) -> Vec<String> {
        let Some(k) = self.verses.get(vi).map(|v| &v.assemblage) else { return Vec::new() };
        let mut noms: Vec<(String, usize)> = Vec::new();
        for i in classe {
            let Some(x) = k.instances.get(*i) else { continue };
            let nom = k.briques.iter().find(|b| b.id == x.brique).map_or(x.brique.clone(), |b| b.nom.clone());
            match noms.iter_mut().find(|(n, _)| *n == nom) {
                Some((_, c)) => *c += 1,
                None => noms.push((nom, 1)),
            }
        }
        noms.into_iter().map(|(n, c)| if c > 1 { format!("×{c} {n}") } else { n }).collect()
    }

    /// Le mode Graphe de la cellule `f` (rectangle `c`) : les classes en pastilles,
    /// les liaisons en traits, la mobilité en tête, les briques de la classe
    /// touchée au bas. Un doigt déplace le dessin, deux le zooment.
    pub(super) fn contenu_graphe(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let col = cx.couleurs();
        let dp = cx.dp;
        let Some(vi) = self.cellules.get(&f).map(|x| x.verse) else { return };
        let Some(v) = self.verses.get(vi) else { return };
        cx.clip(Some(c));
        let Some(g) = v.graphe.clone() else {
            let t = format!("Verrouille une cellule Assembleur de « {} » pour calculer son graphe.", v.nom);
            let t = cx.raccourcir(&t, 13.5, c.w - 24.0 * dp);
            cx.centered(c, &t, 13.5, col.pale);
            cx.clip(None);
            return;
        };
        // En tête, sur deux lignes : les comptes, la mobilité
        let (n, cc, l, sf, m) = g.mobilite();
        let (mr, red) = g.reelle;
        let comptes = format!("{n} classe{} · {l} liaison{} · mobilité {mr}", if n > 1 { "s" } else { "" }, if l > 1 { "s" } else { "" });
        let formule = format!("Grübler 6({n} − {cc} − {l}) + {sf} = {m}{}", match red {
            0 => String::new(),
            1 => " ; 1 contrainte redondante".into(),
            r => format!(" ; {r} contraintes redondantes"),
        });
        // À droite de l'en-tête : l'export GLB et son niveau de détail (6.20)
        let lien = "Exporter en GLB";
        let wl = cx.measure(lien, 13.0) + 12.0 * dp;
        let y1 = c.y + 14.0 * dp;
        cx.text_right(c.right() - 10.0 * dp, y1, lien, 13.0, col.accent);
        let exporter = cx.ui.click(sub_id(NOEUDS, f as usize * 1000 + 990), Rect::new(c.right() - wl - 4.0 * dp, y1 - 11.0 * dp, wl + 4.0 * dp, 22.0 * dp), None);
        let y2 = c.y + 32.0 * dp;
        let mut x = c.right() - 10.0 * dp;
        let mut niveau = None;
        for n in (0..4usize).rev() {
            let t = if n == self.glb_niveau { format!("[{n}]") } else { n.to_string() };
            let w = cx.measure(&t, 13.0);
            cx.text_right(x, y2, &t, 13.0, if n == self.glb_niveau { col.texte } else { col.accent });
            if cx.ui.click(sub_id(NOEUDS, f as usize * 1000 + 991 + n), Rect::new(x - w - 4.0 * dp, y2 - 11.0 * dp, w + 8.0 * dp, 22.0 * dp), None) {
                niveau = Some(n);
            }
            x -= w + 10.0 * dp;
        }
        cx.text_right(x, y2, "niveau", 13.0, col.pale);
        let wd = (c.right() - x) + cx.measure("niveau", 13.0) + 10.0 * dp;
        for (k, t) in [comptes, formule].iter().enumerate() {
            let t = cx.raccourcir(t, 13.5, c.w - 20.0 * dp - if k == 0 { wl } else { wd });
            cx.text_at(c.x + 10.0 * dp, c.y + (14.0 + 18.0 * k as f32) * dp, &t, 13.5, if k == 0 { col.texte } else { col.pale });
        }
        // L'avis du dernier export de ce verse, sous l'en-tête
        let avis = self.avis_glb.as_ref().filter(|(v, _)| *v == vi).map(|(_, t)| t.clone());
        let entete = if let Some(t) = &avis {
            let t = cx.raccourcir(t, 12.5, c.w - 20.0 * dp);
            cx.text_at(c.x + 10.0 * dp, c.y + 50.0 * dp, &t, 12.5, col.pale);
            62.0 * dp
        } else {
            44.0 * dp
        };
        // La place du dessin : sous l'en-tête, au-dessus de la liste des briques
        let choisie = self.classe_choisie.get(&vi).copied().filter(|i| *i < g.classes.len());
        let lignes = choisie.map(|i| self.briques_de(vi, &g.classes[i]));
        let h = 18.0 * dp;
        let bas = lignes.as_ref().map_or(0.0, |l| h * (l.len().min(6) as f32 + 1.0) + 16.0 * dp);
        let zone = Rect::new(c.x, c.y + entete, c.w, (c.h - entete - bas).max(40.0 * dp));
        let (dx, dy, z) = self.vues_graphe.get(&f).copied().unwrap_or((0.0, 0.0, 1.0));
        // La taille de chaque pavé : la plus large de ses deux lignes
        let tailles: Vec<[f32; 2]> = g.classes.iter().enumerate().map(|(i, cl)| {
            let w = (cx.measure(&briques(cl.len(), false), 11.5).max(cx.measure(&format!("{}", i + 1), 14.0)) + 16.0 * dp).max(40.0 * dp);
            [w, 38.0 * dp]
        }).collect();
        let mut pos = cadrer(&g.positions, zone, [64.0 * dp, 26.0 * dp], z);
        ecarter(&mut pos, &tailles, [zone.cx(), zone.y + zone.h / 2.0], [zone.w / 2.0 * z, zone.h / 2.0 * z], 10.0 * dp);
        let ou = |i: usize| [pos[i][0] + dx, pos[i][1] + dy];
        // Les liaisons, leurs genres à côté du trait
        let liee = self.liaison_choisie.get(&vi).filter(|(c, _)| Some(*c) == choisie).map(|(_, e)| *e);
        for (k, e) in g.aretes.iter().enumerate() {
            let (a, b) = (ou(e.a), ou(e.b));
            if liee == Some(k) {
                cx.dl.line(a, b, 5.0 * dp, col.accent);
            } else {
                cx.dl.line(a, b, 3.0 * dp, col.pale);
            }
            let t = if e.n > 1 { format!("{} ×{}", e.genre, e.n) } else { e.genre.clone() };
            let w = cx.measure(&t, 12.0) + 8.0 * dp;
            let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
            let lg = (ux * ux + uy * uy).sqrt().max(1e-3);
            // La normale vers la droite (ou le haut d'un trait horizontal)
            let (mut nx, mut ny) = (-uy / lg, ux / lg);
            if nx < -1e-3 || (nx.abs() <= 1e-3 && ny > 0.0) {
                (nx, ny) = (-nx, -ny);
            }
            let ecart = w / 2.0 * nx.abs() + 9.0 * dp * ny.abs() + 4.0 * dp;
            let (mx, my) = ((a[0] + b[0]) / 2.0 + nx * ecart, (a[1] + b[1]) / 2.0 + ny * ecart);
            let etiquette = Rect::new(mx - w / 2.0, my - 9.0 * dp, w, 18.0 * dp);
            let [sr, sg, sb, _] = col.fond;
            cx.dl.rrect(etiquette, 4.0 * dp, [sr, sg, sb, 200]);
            cx.centered(etiquette, &t, 12.0, col.texte);
        }
        // Les classes : un pavé arrondi, son numéro et sa légende dedans ; le bâti
        // posé sur le symbole de la masse
        let bati = self.bati(vi);
        let mut touchee = None;
        let mut masse = None;
        for (i, cl) in g.classes.iter().enumerate() {
            let p = ou(i);
            let (numero, legende) = (format!("{}", i + 1), briques(cl.len(), false));
            let w = tailles[i][0];
            let rect = Rect::new(p[0] - w / 2.0, p[1] - 19.0 * dp, w, 38.0 * dp);
            if choisie == Some(i) {
                cx.dl.rrect(rect.inset(-3.0 * dp), 10.0 * dp, col.accent);
            }
            let [cr, cg, cb] = COULEURS[i % COULEURS.len()];
            if bati.is_some_and(|(b, _)| b == i) {
                masse = Some((p[0], rect.bottom()));
            }
            cx.dl.rrect(rect, 8.0 * dp, [cr, cg, cb, 255]);
            cx.centered(Rect::new(rect.x, rect.y + 2.0 * dp, w, 18.0 * dp), &numero, 14.0, [255, 255, 255, 255]);
            cx.centered(Rect::new(rect.x, rect.y + 19.0 * dp, w, 16.0 * dp), &legende, 11.5, [255, 255, 255, 225]);
            if c.contains(p[0], p[1]) && cx.ui.click(sub_id(NOEUDS, f as usize * 1000 + i), rect.inset(-4.0 * dp), None) {
                touchee = Some(i);
            }
        }
        // Le symbole de la masse sous le bâti, par-dessus les pavés voisins
        if let Some((x, y)) = masse {
            let y0 = y + 5.0 * dp;
            let [r0, g0, b0, _] = col.fond;
            cx.dl.rrect(Rect::new(x - 18.0 * dp, y, 36.0 * dp, 18.0 * dp), 4.0 * dp, [r0, g0, b0, 220]);
            cx.dl.line([x, y], [x, y0], 2.0 * dp, col.texte);
            for (k, l) in [14.0f32, 9.0, 4.0].iter().enumerate() {
                let yk = y0 + 4.0 * dp * k as f32;
                cx.dl.line([x - l * dp, yk], [x + l * dp, yk], 2.0 * dp, col.texte);
            }
        }
        // Les briques de la classe choisie, au bas
        let mut bati_voulu: Option<Option<usize>> = None;
        let mut recentrer = false;
        if let (Some(i), Some(lignes)) = (choisie, lignes) {
            let haut = h * (lignes.len().min(6) as f32 + 1.0) + 8.0 * dp;
            let b = Rect::new(c.x + 8.0 * dp, c.bottom() - haut - 8.0 * dp, c.w - 16.0 * dp, haut);
            let [sr, sg, sb, _] = col.surface;
            cx.dl.rrect(b, 8.0 * dp, [sr, sg, sb, 235]);
            let [cr, cg, cb] = COULEURS[i % COULEURS.len()];
            // À droite du titre : prendre la classe pour bâti, ou revenir au bâti
            // automatique ; « bâti » au titre de celle qui l'est
            let est_bati = bati.filter(|(x, _)| *x == i);
            let lien = match est_bati {
                None => Some("Prendre pour bâti"),
                Some((_, true)) => Some("Bâti automatique"),
                Some((_, false)) => None,
            };
            let yl = b.y + 4.0 * dp + h / 2.0;
            let mut wl = lien.map_or(0.0, |t| cx.measure(t, 12.5) + 16.0 * dp);
            if let Some(t) = lien {
                cx.text_right(b.right() - 10.0 * dp, yl, t, 12.5, col.accent);
                if cx.ui.click(sub_id(NOEUDS, f as usize * 1000 + 999), Rect::new(b.right() - wl - 4.0 * dp, yl - h / 2.0 - 4.0 * dp, wl + 4.0 * dp, h + 8.0 * dp), None) {
                    bati_voulu = Some(if est_bati.is_some() { None } else { Some(i) });
                }
            }
            // Le bâti : recentrer la construction sur lui (4.10.1)
            if est_bati.is_some() {
                let t = "Recentrer";
                let w = cx.measure(t, 12.5) + 16.0 * dp;
                let droite = b.right() - wl.max(10.0 * dp - 6.0 * dp);
                cx.text_right(droite - 6.0 * dp, yl, t, 12.5, col.accent);
                if cx.ui.click(sub_id(NOEUDS, f as usize * 1000 + 998), Rect::new(droite - w - 2.0 * dp, yl - h / 2.0 - 4.0 * dp, w, h + 8.0 * dp), None) {
                    recentrer = true;
                }
                wl += w;
            }
            let titre = format!("Classe {} : {}{}", i + 1, briques(g.classes[i].len(), false), if est_bati.is_some() { " · bâti" } else { "" });
            let titre = cx.raccourcir(&titre, 13.0, b.w - 20.0 * dp - wl);
            cx.text_at(b.x + 10.0 * dp, yl, &titre, 13.0, [cr, cg, cb, 255]);
            for (k, t) in lignes.iter().take(6).enumerate() {
                let t = if k == 5 && lignes.len() > 6 { "…".to_string() } else { cx.raccourcir(t, 12.5, b.w - 24.0 * dp) };
                cx.text_at(b.x + 16.0 * dp, b.y + 4.0 * dp + h * (k as f32 + 1.5), &t, 12.5, col.texte);
            }
        }
        cx.clip(None);
        if let Some(n) = niveau {
            self.active = f;
            self.glb_niveau = n;
        }
        if exporter {
            self.active = f;
            let r = self.exporter_glb(vi, self.glb_niveau);
            self.avis_glb = Some((vi, r.unwrap_or_else(|e| e)));
        }
        if let Some(b) = bati_voulu {
            self.active = f;
            if let Err(e) = self.choisir_bati(vi, b) {
                self.avis_assemblage = Some(e);
            }
        }
        if recentrer {
            self.active = f;
            self.avis_assemblage = Some(self.recentrer_bati(vi).unwrap_or_else(|e| e));
        }
        if let Some(i) = touchee {
            self.active = f;
            if choisie == Some(i) {
                self.classe_choisie.remove(&vi);
            } else {
                self.classe_choisie.insert(vi, i);
            }
        }
    }

    /// Pour le pilote : le graphe du verse de la cellule `f`.
    pub(super) fn decrire_graphe(&self, f: CelluleId) -> Result<String, String> {
        let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("pas de cellule")?;
        let v = self.verses.get(vi).ok_or("pas de verse")?;
        let g = v.graphe.as_ref().ok_or(format!("pas de graphe pour « {} » : verrouiller une de ses cellules Assembleur", v.nom))?;
        let (n, cc, l, sf, m) = g.mobilite();
        let (mr, red) = g.reelle;
        let mut s = format!("graphe de « {} » ({}) : {n} classes, {cc} composantes, {l} liaisons, Σf = {sf}, M = {mr} (Grübler {m}, {red} contraintes redondantes)\n", v.nom, g.construction);
        for (i, cl) in g.classes.iter().enumerate() {
            s += &format!("classe {} : {}\n", i + 1, self.briques_de(vi, cl).join(", "));
        }
        for e in &g.aretes {
            s += &format!("liaison {}–{} : {} « {} », {} ddl{}\n", e.a + 1, e.b + 1, e.genre, e.liaison, e.f, if e.n > 1 { format!(", {} jonctions coaxiales", e.n) } else { String::new() });
        }
        if let Some((b, choisi)) = self.bati(vi) {
            s += &format!("bâti : classe {}{}\n", b + 1, if choisi { " (choisi)" } else { " (automatique)" });
        }
        if let Some(i) = self.classe_choisie.get(&vi) {
            s += &format!("classe choisie : {}\n", i + 1);
            s += &self.decrire_liaisons_classe(vi);
        }
        Ok(s)
    }
}
