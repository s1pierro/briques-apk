//! Écriture d'un fichier GLB (glTF 2.0 binaire, 6.20) : une armature (une peau
//! dont les os sont des nœuds) et un maillage dont chaque sommet suit un seul
//! os, une primitive par matériau. Sans dépendance : le JSON est écrit à la
//! main, les nombres en petit-boutiste.

/// Un os : un nœud de l'armature, posé dans le repère de son parent.
pub struct Os {
    pub nom: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    /// Quaternion x, y, z, w.
    pub rotation: [f32; 4],
    /// Sa pose dans le monde, pour la matrice de liaison inverse.
    pub monde: ([f32; 3], [f32; 4]),
    /// Un objet JSON (`{…}`) ou rien.
    pub extras: String,
}

pub struct Materiau {
    pub nom: String,
    /// Couleur sRGB, de 0 à 1 (le glTF la veut linéaire : convertie à l'écriture).
    pub couleur: [f32; 3],
    pub rugosite: f32,
}

/// Des triangles d'un même matériau : trois sommets chacun, à la suite.
pub struct Primitive {
    pub materiau: usize,
    pub positions: Vec<[f32; 3]>,
    pub normales: Vec<[f32; 3]>,
    /// L'os de chaque sommet (poids 1).
    pub os: Vec<u16>,
}

pub struct Scene {
    pub nom: String,
    pub os: Vec<Os>,
    pub materiaux: Vec<Materiau>,
    pub primitives: Vec<Primitive>,
    /// Un objet JSON (`{…}`) ou rien.
    pub extras: String,
}

/// Une chaîne JSON, guillemets compris.
pub fn texte(s: &str) -> String {
    let mut r = String::with_capacity(s.len() + 2);
    r.push('"');
    for c in s.chars() {
        match c {
            '"' => r.push_str("\\\""),
            '\\' => r.push_str("\\\\"),
            '\n' => r.push_str("\\n"),
            '\r' => r.push_str("\\r"),
            '\t' => r.push_str("\\t"),
            c if (c as u32) < 0x20 => r.push_str(&format!("\\u{:04x}", c as u32)),
            c => r.push(c),
        }
    }
    r.push('"');
    r
}

/// Un nombre JSON (un non-fini devient 0).
pub fn nombre(x: f32) -> String {
    if x.is_finite() {
        format!("{x}")
    } else {
        "0".into()
    }
}

pub fn liste(v: &[f32]) -> String {
    format!("[{}]", v.iter().map(|x| nombre(*x)).collect::<Vec<_>>().join(","))
}

fn lineaire(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// La matrice (colonnes d'abord) inverse de la pose `t`, `q`.
fn inverse_pose(t: [f32; 3], q: [f32; 4]) -> [f32; 16] {
    let n = (q.iter().map(|x| x * x).sum::<f32>()).sqrt().max(1e-12);
    let [x, y, z, w] = q.map(|c| c / n);
    // La rotation (lignes)
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    // Son inverse est sa transposée ; la translation devient -Rᵀ t
    let mut m = [0.0f32; 16];
    for col in 0..3 {
        for lig in 0..3 {
            m[col * 4 + lig] = r[col][lig];
        }
    }
    for lig in 0..3 {
        m[12 + lig] = -(0..3).map(|k| r[k][lig] * t[k]).sum::<f32>();
    }
    m[15] = 1.0;
    m
}

struct Tampon {
    bin: Vec<u8>,
    vues: Vec<String>,
    accesseurs: Vec<String>,
}

impl Tampon {
    fn vue(&mut self, octets: &[u8], cible: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let debut = self.bin.len();
        self.bin.extend_from_slice(octets);
        let cible = cible.map_or(String::new(), |c| format!(",\"target\":{c}"));
        self.vues.push(format!("{{\"buffer\":0,\"byteOffset\":{debut},\"byteLength\":{}{cible}}}", octets.len()));
        self.vues.len() - 1
    }

    fn accesseur(&mut self, vue: usize, composante: u32, n: usize, genre: &str, plus: &str) -> usize {
        self.accesseurs.push(format!("{{\"bufferView\":{vue},\"componentType\":{composante},\"count\":{n},\"type\":\"{genre}\"{plus}}}"));
        self.accesseurs.len() - 1
    }
}

/// Le fichier GLB de la scène.
pub fn ecrire(s: &Scene) -> Vec<u8> {
    let mut t = Tampon { bin: Vec::new(), vues: Vec::new(), accesseurs: Vec::new() };
    let mut primitives = Vec::new();
    for p in s.primitives.iter().filter(|p| !p.positions.is_empty()) {
        let n = p.positions.len();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut octets = Vec::with_capacity(n * 12);
        for v in &p.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
                octets.extend_from_slice(&v[k].to_le_bytes());
            }
        }
        let vue = t.vue(&octets, Some(34962));
        let pos = t.accesseur(vue, 5126, n, "VEC3", &format!(",\"min\":{},\"max\":{}", liste(&lo), liste(&hi)));
        let octets: Vec<u8> = p.normales.iter().flat_map(|v| v.iter().flat_map(|x| x.to_le_bytes())).collect();
        let vue = t.vue(&octets, Some(34962));
        let nor = t.accesseur(vue, 5126, n, "VEC3", "");
        let octets: Vec<u8> = p.os.iter().flat_map(|o| [*o, 0, 0, 0].into_iter().flat_map(|x| x.to_le_bytes())).collect();
        let vue = t.vue(&octets, Some(34962));
        let jnt = t.accesseur(vue, 5123, n, "VEC4", "");
        let octets: Vec<u8> = (0..n).flat_map(|_| [255u8, 0, 0, 0]).collect();
        let vue = t.vue(&octets, Some(34962));
        let pds = t.accesseur(vue, 5121, n, "VEC4", ",\"normalized\":true");
        let octets: Vec<u8> = (0..n as u32).flat_map(|i| i.to_le_bytes()).collect();
        let vue = t.vue(&octets, Some(34963));
        let ind = t.accesseur(vue, 5125, n, "SCALAR", "");
        primitives.push(format!("{{\"attributes\":{{\"POSITION\":{pos},\"NORMAL\":{nor},\"JOINTS_0\":{jnt},\"WEIGHTS_0\":{pds}}},\"indices\":{ind},\"material\":{}}}", p.materiau));
    }
    // Les matrices de liaison inverses
    let octets: Vec<u8> = s.os.iter().flat_map(|o| inverse_pose(o.monde.0, o.monde.1)).flat_map(|x| x.to_le_bytes()).collect();
    let vue = t.vue(&octets, None);
    let ibm = t.accesseur(vue, 5126, s.os.len(), "MAT4", "");
    // Les nœuds : les os, puis celui du maillage
    let mut noeuds = Vec::new();
    for (i, o) in s.os.iter().enumerate() {
        let enfants: Vec<String> = s.os.iter().enumerate().filter(|(_, x)| x.parent == Some(i)).map(|(k, _)| k.to_string()).collect();
        let mut n = format!("{{\"name\":{},\"translation\":{},\"rotation\":{}", texte(&o.nom), liste(&o.translation), liste(&o.rotation));
        if !enfants.is_empty() {
            n += &format!(",\"children\":[{}]", enfants.join(","));
        }
        if !o.extras.is_empty() {
            n += &format!(",\"extras\":{}", o.extras);
        }
        n.push('}');
        noeuds.push(n);
    }
    let maillage = noeuds.len();
    noeuds.push(format!("{{\"name\":{},\"mesh\":0,\"skin\":0}}", texte(&s.nom)));
    let mut racines: Vec<String> = s.os.iter().enumerate().filter(|(_, o)| o.parent.is_none()).map(|(i, _)| i.to_string()).collect();
    racines.push(maillage.to_string());
    let materiaux: Vec<String> = s
        .materiaux
        .iter()
        .map(|m| {
            let c = m.couleur.map(lineaire);
            format!("{{\"name\":{},\"pbrMetallicRoughness\":{{\"baseColorFactor\":{},\"metallicFactor\":0,\"roughnessFactor\":{}}}}}", texte(&m.nom), liste(&[c[0], c[1], c[2], 1.0]), nombre(m.rugosite.clamp(0.0, 1.0)))
        })
        .collect();
    let extras = if s.extras.is_empty() { String::new() } else { format!(",\"extras\":{}", s.extras) };
    while t.bin.len() % 4 != 0 {
        t.bin.push(0);
    }
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Briques\"}},\"scene\":0,\"scenes\":[{{\"name\":{},\"nodes\":[{}]{extras}}}],\"nodes\":[{}],\"meshes\":[{{\"name\":{},\"primitives\":[{}]}}],\"skins\":[{{\"name\":\"armature\",\"inverseBindMatrices\":{ibm},\"joints\":[{}]}}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        texte(&s.nom),
        racines.join(","),
        noeuds.join(","),
        texte(&s.nom),
        primitives.join(","),
        (0..s.os.len()).map(|i| i.to_string()).collect::<Vec<_>>().join(","),
        materiaux.join(","),
        t.accesseurs.join(","),
        t.vues.join(","),
        t.bin.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + t.bin.len();
    let mut f = Vec::with_capacity(total);
    f.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    f.extend_from_slice(&2u32.to_le_bytes());
    f.extend_from_slice(&(total as u32).to_le_bytes());
    f.extend_from_slice(&(json.len() as u32).to_le_bytes());
    f.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    f.extend_from_slice(&json);
    f.extend_from_slice(&(t.bin.len() as u32).to_le_bytes());
    f.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    f.extend_from_slice(&t.bin);
    f
}
