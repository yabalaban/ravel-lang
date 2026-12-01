// Text is an immutable sequence of Unicode scalars. Resources and slices may
// carry source locations on their scalar storage.
export type Text = opaque { scalars: Array<Char> }

export fn from_scalars(_ scalars: Array<Char>) -> Text { Text { scalars: scalars } }
