//! Les plugins de Studio : un fichier à installer, et des scripts qui ne touchent qu'au film.
//! Voir README.md pour en écrire un.

mod bac;
mod catalogue;
mod essai;
mod exemples;
mod fichier;
mod magasin;

pub use catalogue::{CATALOGUE, Entree, adresse as adresse_du_catalogue, lire_catalogue};
pub use bac::{Composant, Demande, Panne, Reponse, Valeur, Valeurs, executer};
pub use essai::{essayer, verifier};
pub use exemples::EXEMPLES;
pub use fichier::{Bouton, EXTENSION, Evenement, OCTETS_MAX, Ou, Palette, Plugin, ThemePlugin};
pub use magasin::{Installe, Magasin};
