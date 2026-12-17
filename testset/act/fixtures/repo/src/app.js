export function addNote(list, text) { return [...list, { text, at: Date.now() }]; }
