// Text is an immutable sequence of Unicode scalars. Resources and slices may
// carry source locations on their scalar storage.
type Text = opaque { scalars: Array<Char> }

fn from_scalars(_ scalars: Array<Char>) -> Text { Text { scalars: scalars } }

// Sharing the scalar storage keeps the source span until a copy is edited.
fn scalars(_ value: Text) -> Array<Char> { value.scalars }
