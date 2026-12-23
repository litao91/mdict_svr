const byId = id => document.getElementById(id);
const word = byId('word');
const dict = byId('dict');
const statusLine = byId('status');
const result = byId('result');
const shelf = byId('shelf');
const definition = byId('definition');
let pending;
let observer;
let audio;

async function request(path, options) {
  const response = await fetch(path, options);
  if (response.status === 401) {
    location.replace('/login');
    throw new Error('Sign in again to continue.');
  }
  if (response.status === 404) {
    throw new Error('No entry found. Check the spelling or try another dictionary.');
  }
  if (!response.ok) throw new Error('Unable to load the dictionary. Please try again.');
  return response;
}

byId('logout').onclick = async () => {
  try {
    await request('/session', {method: 'DELETE'});
    location.replace('/login');
  } catch {
    statusLine.textContent = 'Could not sign out. Please try again.';
  }
};
window.onpageshow = event => {
  if (event.persisted) location.reload();
};

function renderDefinition(html) {
  // Keep dictionary markup and styles isolated. Only the parent handles navigation.
  const frame = document.createElement('iframe');
  frame.title = 'Definition';
  frame.sandbox = 'allow-same-origin';
  frame.onload = () => {
    const doc = frame.contentDocument;
    if (!doc) return;
    observer?.disconnect();
    observer = new ResizeObserver(() => {
      frame.style.height = Math.ceil(doc.body.getBoundingClientRect().height) + 24 + 'px';
    });
    observer.observe(doc.body);
    doc.addEventListener('click', event => {
      const link = event.target.closest('a[href]');
      if (!link) return;
      event.preventDefault();
      const url = new URL(link.href, location.href);
      if (url.origin !== location.origin) return;
      if (url.pathname === '/lookup' && url.searchParams.has('word')) {
        word.value = url.searchParams.get('word');
        search();
      } else if (url.pathname.startsWith('/res/')) {
        audio?.pause();
        audio = new Audio(url.href);
        audio.play().catch(() => statusLine.textContent = 'This recording is unavailable.');
      } else if (url.hash) {
        doc.getElementById(url.hash.slice(1))?.scrollIntoView();
      }
    });
  };
  frame.srcdoc = `<!doctype html><meta charset="utf-8"><style>
    body { margin: 0; display: flow-root; overflow-wrap: anywhere; color: #183531; font: 17px/1.65 system-ui, sans-serif }
    img, video { max-width: 100%; height: auto } a { color: #116c57 }
    h3 { font: 600 16px system-ui; color: #116c57 } hr { border: 0; border-top: 1px solid #dfebe5; margin: 1.5em 0 }
  </style>` + html;
  definition.replaceChildren(frame);
}

async function search() {
  pending?.abort();
  observer?.disconnect();
  audio?.pause();
  definition.replaceChildren();
  result.hidden = true;
  const query = word.value.trim();
  shelf.hidden = !!query;
  statusLine.textContent = '';
  for (const button of byId('list').children) {
    button.setAttribute('aria-pressed', button.value === dict.value);
  }
  if (!query) return;

  const controller = new AbortController();
  pending = controller;
  statusLine.textContent = 'Searching…';
  const params = new URLSearchParams({word: query, format: 'json'});
  if (dict.value) params.set('dict', dict.value);
  try {
    const response = await request('/lookup?' + params, {signal: controller.signal});
    const data = await response.json();
    if (controller.signal.aborted) return;
    statusLine.textContent = '';
    result.hidden = false;
    byId('headword').textContent = data.word;
    byId('sources').textContent = data.dictionaries.join(' · ');
    renderDefinition(data.html);
  } catch (error) {
    if (!controller.signal.aborted) statusLine.textContent = error.message;
  }
}

word.form.onsubmit = event => {
  event.preventDefault();
  search();
};
word.oninput = () => { if (!word.value.trim()) search(); };
dict.onchange = search;
byId('clear').onclick = () => {
  word.value = '';
  search();
  word.focus();
};

async function loadLibrary() {
  const {dictionaries} = await (await request('/dicts')).json();
  const total = dictionaries.reduce((n, d) => n + d.entries, 0);
  const count = n => n.toLocaleString() + (n === 1 ? ' entry' : ' entries');
  byId('summary').textContent = dictionaries.length +
    (dictionaries.length === 1 ? ' dictionary' : ' dictionaries') + ' · ' + count(total);

  for (const d of dictionaries) {
    const title = d.title || d.name;
    dict.add(new Option(title, d.name));
    const button = document.createElement('button');
    button.value = d.name;
    button.setAttribute('aria-pressed', 'false');
    const titleNode = document.createElement('strong');
    titleNode.textContent = title;
    const info = document.createElement('small');
    info.textContent = (title !== d.name ? d.name + ' · ' : '') + count(d.entries);
    button.append(titleNode, info);
    button.onclick = () => {
      dict.value = dict.value === d.name ? '' : d.name;
      word.focus();
      search();
    };
    byId('list').append(button);
  }
  shelf.hidden = !!word.value.trim();
}

loadLibrary().catch(error => byId('summary').textContent = error.message);
