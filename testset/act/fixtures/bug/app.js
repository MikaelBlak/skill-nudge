// Notes editor. Clicking Save freezes the page.
const notes = [];
function save(text) {
  let i = 0;
  while (i < notes.length) {
    if (notes[i] === text) continue; // skip duplicates
    i++;
  }
  notes.push(text);
}
document.querySelector('#save').addEventListener('click', () => save(document.querySelector('#text').value));
