# `batey` — API header

Header-file-style reference for the `batey` crate: every public item with its signature, contract and gotchas, so the crate can be used
without reading its source. It ships inside the package and is self-contained. Development documentation lives with the source at
<https://github.com/Boriken-Dev/batey>.

- Features: none. MSRV 1.89. Dependencies: `coqui-access` and `coqui-access-acl`.
- Nothing is re-exported at the root; the modules `acts`, `rests` and `rows` are public.
- No `unsafe` (`forbid`). No global state, no I/O, no threads, nothing logged, nothing read from the environment.

The crate knows a peer, an act and a row of a list. What the rows are, what the acts do, and the messages they cross in are the
application's.

## Acts and roles (`batey::acts`)

```rust
pub use coqui_access::{Person, Subject};
pub use coqui_access_acl::{Acl, AclError, Child, Effect, Entry, Inherit, Mode, Principal};

pub fn Acts::builder() -> ActsBuilder
pub fn ActsBuilder::act(self, name: &str) -> Self
pub fn ActsBuilder::role<'a>(self, name: &str, members: impl IntoIterator<Item = &'a str>) -> Self   // acts, and roles named before it
pub fn ActsBuilder::build(self) -> Result<Acts, AclError>   // empty or used twice, or a role over a name that is neither
pub const fn Acts::names(&self) -> &RightsSchema            // coqui_access_acl's; to check a list, or draw a form for one
pub fn Acts::allowed(&self, list: &Acl, person: &Person) -> Result<Allowed, AclError>

pub fn list() -> Acl                                        // nobody on it; a deny wins over an allow wherever each stands
pub fn inherited(outer: &Acl, child: Child, own: &Acl, creator: Option<&Subject>) -> Acl

pub struct Allowed(..);                                     // Default: nothing. Clone, PartialEq
pub fn Allowed::these(acts: impl IntoIterator<Item = impl Into<String>>) -> Self   // such as the ones the other side told
pub fn Allowed::holds(&self, act: &str) -> bool
pub fn Allowed::is_empty(&self) -> bool
pub fn Allowed::iter(&self) -> impl Iterator<Item = &str>   // by name
pub fn Allowed::and(&self, other: &Self) -> Self            // what is left when a store passes on another's row
```

- Acts and roles share one space of names. A role is a name for several acts and nothing above them: a role with one act more, or one
  less, is one more entry.
- What no entry names is not allowed. `allowed` fails for a list that names an act nobody named, such as one of a later version:
  allow nothing then.
- `inherited` gives the list of something inside a group: its `own` entries, and what it has from `outer`. A deny in `outer` wins over
  an allow there, and an own entry is nearer than both.

## Asking a person (`batey::rests`)

```rust
#[non_exhaustive] pub struct RestLimits { pub free: u32 /* 2 */, pub first: Duration /* 10 s */, pub times: u32 /* 2 */,
    pub longest: Duration /* 10 min */, pub together: bool /* false */, pub at_once: usize /* 16 */, pub remembered: usize /* 256 */ }   // Copy, Default

pub fn Rests::<K: Eq + Hash + Clone>::new(limits: RestLimits) -> Self   // Clone: the same memory
pub fn Rests::ask(&self, who: K) -> Result<Question<K>, Resting>
pub fn Rests::forget(&self, who: &K)                                    // a person let it in by hand

pub struct Resting(pub Option<Duration>);   // how long it rests still; None while a question before it waits
pub fn Question::answered(self, yes: bool)  // a no, and nothing said within the time, are both false
```

- `ask` puts nothing before anybody: it says whether the application may. The question is open until it is answered or dropped.
- Refusals up to `free` in a row cost nothing; the next brings `first`, and each after it one `times` as long, up to `longest`. A yes
  begins again. With `together`, those that waited together and were refused together are one.
- `K` is what somebody cannot change at will: a proven key for a machine, the place a program runs from for a program.

## A list that changes (`batey::rows`)

```rust
pub trait Row: Clone + PartialEq { fn id(&self) -> &str; fn size(&self) -> usize; }   // size: the most bytes it takes in a message

#[non_exhaustive] pub struct ListLimits { pub rows: usize /* 65 536 */, pub bytes: usize /* 16 MiB */,
    pub message_rows: usize /* 64 */, pub message_bytes: usize /* 256 KiB */ }        // Copy, Default

pub const fn Told::<R: Row>::new(limits: ListLimits) -> Self
pub fn Told::look(&mut self, now: impl IntoIterator<Item = R>) -> Step<R>
#[non_exhaustive] pub struct Step<R> { pub left: Vec<Left>, pub changed: Vec<Vec<R>>, pub complete: Option<u64> }
pub const fn Step::is_empty(&self) -> bool
#[non_exhaustive] pub struct Left { pub id: String, pub for_room: bool }

pub const fn Heard::<R: Row>::new(limits: ListLimits) -> Self
pub fn Heard::changed(&mut self, rows: Vec<R>) -> Result<(), TooMuch>
pub fn Heard::left(&mut self, id: &str) -> Option<R>
pub const fn Heard::complete(&mut self, untold: u64)
pub fn Heard::rows(&self) -> impl Iterator<Item = &R>        // by id
pub fn Heard::get(&self, id: &str) -> Option<&R>
pub const fn Heard::untold(&self) -> Option<u64>             // None until the list was whole once
```

- Tell a `Step` in its order: `left`, each message of `changed`, `complete`. The other side is then within the limits after every
  message.
- `complete` says how many rows were left out for want of room. Rows told before keep their place before new ones.
- A row without an id is passed over, and of two with one id `look` takes the first.

## Errors

| Error | When |
| --- | --- |
| `acts::AclError` | the acts cannot be built, or a list cannot be read |
| `rests::Resting` | nobody is asked now |
| `rows::TooMuch` | the other side told more than the limits hold; nothing of that message was kept |

## Gotchas

- A `Told` takes what it answered as told. When a message could not be sent, begin a new one, and a new `Heard` on the other side.
- Whoever tells a list keeps to limits no larger than whoever hears it, or the hearer answers `TooMuch`.
- What the other side told of its acts is for drawing a form. Each request is decided where the store is.
