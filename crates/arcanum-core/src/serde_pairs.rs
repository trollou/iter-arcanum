//! Spec #299 : JSON n'accepte que des clés texte ; une table indexée par case ou par emplacement
//! s'écrit en liste de paires `[clé, valeur]`, pour les traces de l'arène.

use serde::Serializer;

/// `#[serde(serialize_with = "crate::serde_pairs::serialize")]` sur une table.
pub(crate) fn serialize<'a, M, K, V, S>(map: &'a M, serializer: S) -> Result<S::Ok, S::Error>
where
    &'a M: IntoIterator<Item = (&'a K, &'a V)>,
    K: serde::Serialize + 'a,
    V: serde::Serialize + 'a,
    S: Serializer,
{
    serializer.collect_seq(map)
}
