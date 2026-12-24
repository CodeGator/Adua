//! What a file format keeps of a song that the model doesn't hold, to write it back when the
//! song is saved in that format again. The model only carries it: what is in it, and what
//! it means, is for the format that put it there to say (see `gpkeep` in `adua-formats`).

use std::any::Any;
use std::fmt::Debug;
use std::sync::Arc;

/// Data a file format keeps. Anything that can be compared and copied will do.
pub trait KeptData: Any + Send + Sync + Debug {
    /// The data as `Any`, to get its type back.
    fn as_any(&self) -> &dyn Any;
    /// The data as `Any`, to change it.
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// Whether the other is the same kind of data, and equal.
    fn same(&self, other: &dyn KeptData) -> bool;
}

impl<T: Any + Send + Sync + Debug + PartialEq> KeptData for T {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn same(&self, other: &dyn KeptData) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|o| o == self)
    }
}

/// Kept data, shared between copies of the song until one of them changes it.
#[derive(Clone)]
pub struct Kept(Arc<dyn KeptData>);

impl Kept {
    /// Keeps `data`.
    pub fn new<T: KeptData>(data: T) -> Kept {
        Kept(Arc::new(data))
    }

    /// The data, when it is of this type.
    pub fn get<T: KeptData>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }

    /// The data to change, when it is of this type. A copy another song shares is
    /// copied first.
    pub fn make_mut<T: KeptData + Clone>(&mut self) -> Option<&mut T> {
        if Arc::get_mut(&mut self.0).is_none() {
            let own = self.get::<T>()?.clone();
            self.0 = Arc::new(own);
        }
        Arc::get_mut(&mut self.0)?.as_any_mut().downcast_mut::<T>()
    }
}

impl PartialEq for Kept {
    fn eq(&self, other: &Kept) -> bool {
        self.0.same(&*other.0)
    }
}

impl Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Default)]
    struct Notes(Vec<u8>);

    #[derive(Clone, Debug, PartialEq, Default)]
    struct Other(u8);

    #[test]
    fn kept_data_is_found_by_its_type_and_compared() {
        let a = Kept::new(Notes(vec![1, 2]));
        assert_eq!(a.get::<Notes>(), Some(&Notes(vec![1, 2])));
        assert!(a.get::<Other>().is_none());
        assert_eq!(a, Kept::new(Notes(vec![1, 2])));
        assert!(a != Kept::new(Notes(vec![1])));
        assert!(a != Kept::new(Other(1)));
    }

    #[test]
    fn a_shared_copy_is_copied_before_it_changes() {
        let mut one = Kept::new(Notes(vec![1]));
        let two = one.clone();
        one.make_mut::<Notes>().unwrap().0.push(2);
        assert_eq!(one.get::<Notes>().unwrap().0, [1, 2]);
        assert_eq!(
            two.get::<Notes>().unwrap().0,
            [1],
            "the other copy is as it was"
        );
        // Changed in place once it is alone, and not as the wrong type.
        one.make_mut::<Notes>().unwrap().0.push(3);
        assert!(one.make_mut::<Other>().is_none());
        assert_eq!(one.get::<Notes>().unwrap().0, [1, 2, 3]);
    }
}
