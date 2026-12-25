//! Le socle méca (types de slots et liaisons de base, écrits quand leurs dossiers
//! manquent, au premier lancement) et les exemples que le lien « Installer les
//! exemples » du panneau Constructions écrit dans le catalogue (fichiers de
//! socle/ et exemples/ du dépôt, embarqués dans l'APK).

/// Les fichiers du socle dans meca/slots.
pub const SOCLE_SLOTS: &[(&str, &str)] = &[
    ("st-8durhr3.slot", include_str!("../socle/slots/st-8durhr3.slot")),
    ("st-h0fwzps.slot", include_str!("../socle/slots/st-h0fwzps.slot")),
    ("st-hvq44gj.slot", include_str!("../socle/slots/st-hvq44gj.slot")),
    ("st-kv5ni7k.slot", include_str!("../socle/slots/st-kv5ni7k.slot")),
    ("st-muu7dd0.slot", include_str!("../socle/slots/st-muu7dd0.slot")),
    ("st-nc0rrtq.slot", include_str!("../socle/slots/st-nc0rrtq.slot")),
    ("st-s1t739k.slot", include_str!("../socle/slots/st-s1t739k.slot")),
];

/// Les fichiers du socle dans meca/liaisons.
pub const SOCLE_LIAISONS: &[(&str, &str)] = &[
    ("li-fvn8n15.liaison", include_str!("../socle/liaisons/li-fvn8n15.liaison")),
    ("li-qdbuh7g.liaison", include_str!("../socle/liaisons/li-qdbuh7g.liaison")),
];

/// Les fichiers des exemples, par chemin dans le catalogue.
pub const EXEMPLES: &[(&str, &str)] = &[
    ("aspects/as-292929.aspect", include_str!("../exemples/scooter/aspects/as-292929.aspect")),
    ("aspects/as-363636.aspect", include_str!("../exemples/scooter/aspects/as-363636.aspect")),
    ("aspects/as-b4b4b4.aspect", include_str!("../exemples/scooter/aspects/as-b4b4b4.aspect")),
    ("aspects/as-bababa.aspect", include_str!("../exemples/scooter/aspects/as-bababa.aspect")),
    ("aspects/as-brut.aspect", include_str!("../exemples/scooter/aspects/as-brut.aspect")),
    ("aspects/as-ffffff.aspect", include_str!("../exemples/scooter/aspects/as-ffffff.aspect")),
    ("aspects/as-my25l7yz.aspect", include_str!("../exemples/scooter/aspects/as-my25l7yz.aspect")),
    ("aspects/as-usine.aspect", include_str!("../exemples/scooter/aspects/as-usine.aspect")),
    ("briques/br-my0op8u0.brique", include_str!("../exemples/scooter/briques/br-my0op8u0.brique")),
    ("briques/br-my21s6jw.brique", include_str!("../exemples/scooter/briques/br-my21s6jw.brique")),
    ("briques/br-my328bvf.brique", include_str!("../exemples/scooter/briques/br-my328bvf.brique")),
    ("briques/br-my32hm3l.brique", include_str!("../exemples/scooter/briques/br-my32hm3l.brique")),
    ("briques/br-my3crmp1.brique", include_str!("../exemples/scooter/briques/br-my3crmp1.brique")),
    ("constructions/co-my23i3yr.construction", include_str!("../exemples/scooter/constructions/co-my23i3yr.construction")),
    ("profils/pf-cercle-16.profil", include_str!("../exemples/scooter/profils/pf-cercle-16.profil")),
    ("profils/pf-cercle-35.profil", include_str!("../exemples/scooter/profils/pf-cercle-35.profil")),
    ("profils/pf-jante-10-350.profil", include_str!("../exemples/scooter/profils/pf-jante-10-350.profil")),
    ("profils/pf-my1kbi3s.profil", include_str!("../exemples/scooter/profils/pf-my1kbi3s.profil")),
    ("profils/pf-my1kd61d.profil", include_str!("../exemples/scooter/profils/pf-my1kd61d.profil")),
    ("profils/pf-my2y2pfa.profil", include_str!("../exemples/scooter/profils/pf-my2y2pfa.profil")),
    ("profils/pf-pneu-150-80-10-carcasse.profil", include_str!("../exemples/scooter/profils/pf-pneu-150-80-10-carcasse.profil")),
    ("profils/pf-tambour-110.profil", include_str!("../exemples/scooter/profils/pf-tambour-110.profil")),
    ("profils/pf-te-booster.profil", include_str!("../exemples/scooter/profils/pf-te-booster.profil")),
    ("reseaux/rs-booster-avant.reseau", include_str!("../exemples/scooter/reseaux/rs-booster-avant.reseau")),
    ("reseaux/rs-booster-boucle.reseau", include_str!("../exemples/scooter/reseaux/rs-booster-boucle.reseau")),
    ("reseaux/rs-booster-douille.reseau", include_str!("../exemples/scooter/reseaux/rs-booster-douille.reseau")),
];
