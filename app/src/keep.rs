//! What the windows and controls remember from one picture to the next: which folders are open, where a list is, a text that
//! is still being typed. Everything has a name (an `Id`) and a type; one name can have values of more than one type.

use egui::{Context, Id};
use crate::ui::Ui;
use parking_lot::Mutex;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub trait Value: Any + Send + Sync {}
impl<T: Any + Send + Sync> Value for T {}

#[derive(Default)]
pub struct Kept(HashMap<(TypeId, Id), Box<dyn Any + Send + Sync>>);

impl Kept {
    pub fn get<T: Value + Clone>(&self, id: Id) -> Option<T> {
        self.0.get(&(TypeId::of::<T>(), id))?.downcast_ref().cloned()
    }

    pub fn set<T: Value>(&mut self, id: Id, value: T) {
        self.0.insert((TypeId::of::<T>(), id), Box::new(value));
    }

    /// The value there; the first time that of `new`.
    pub fn get_or<T: Value>(&mut self, id: Id, new: impl FnOnce() -> T) -> &mut T {
        self.0.entry((TypeId::of::<T>(), id)).or_insert_with(|| Box::new(new())).downcast_mut().expect("the type is part of the key")
    }

    /// Forgets the value and returns it.
    pub fn take<T: Value>(&mut self, id: Id) -> Option<T> {
        self.0.remove(&(TypeId::of::<T>(), id))?.downcast().ok().map(|v| *v)
    }

    /// Forgets all values of a type.
    pub fn forget_all<T: Value>(&mut self) {
        self.0.retain(|(of, _), _| *of != TypeId::of::<T>());
    }
}

pub trait Keep {
    /// Works with what is kept. Within `f` it is locked, so `f` must not come here again.
    fn kept<R>(&self, f: impl FnOnce(&mut Kept) -> R) -> R;
}

impl Keep for Context {
    fn kept<R>(&self, f: impl FnOnce(&mut Kept) -> R) -> R {
        // (egui only keeps the store itself, so that each context has its own.)
        let all = self.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Kept>>>(Id::NULL).clone());
        let mut all = all.lock();
        f(&mut all)
    }
}

impl Keep for Ui {
    fn kept<R>(&self, f: impl FnOnce(&mut Kept) -> R) -> R {
        self.ctx().kept(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_by_name_and_type() {
        let ctx = Context::default();
        let (a, b) = (Id::new("a"), Id::new("b"));
        ctx.kept(|k| {
            k.set(a, 1u8);
            k.set(a, String::from("one"));
            k.set(b, 2u8);
            assert_eq!((k.get::<u8>(a), k.get::<String>(a), k.get::<u8>(b), k.get::<String>(b)), (Some(1), Some("one".into()), Some(2), None));
            *k.get_or(b, || 9u8) += 1;
            assert_eq!((*k.get_or(b, || 9u8), *k.get_or(b, || 7i64)), (3, 7));
        });
        // The same from elsewhere; another context has nothing.
        assert_eq!(ctx.clone().kept(|k| (k.take::<String>(a), k.take::<String>(a))), (Some("one".into()), None));
        assert_eq!(Context::default().kept(|k| k.get::<u8>(a)), None);
        ctx.kept(|k| {
            k.forget_all::<u8>();
            assert_eq!((k.get::<u8>(a), k.get::<u8>(b), k.get::<i64>(b)), (None, None, Some(7)));
        });
    }
}
