const byId = id => document.getElementById(id);
const word = byId('word');
const definition = byId('definition');
const article = document.querySelector('article');
const statusLine = byId('status');
const preview = byId('preview');
const visits = [];
let visit = -1;
let dictionary = localStorage.getItem('dictionary') || '';
let hover = localStorage.getItem('hover') === 'true';
let original = false;
let fontSize = 17;
let current = '';
let snapback = '';
let suggestions = [];
let pending, suggesting, suggestTimer, observer, audio, noticeTimer;

function notify(text) {
  byId('notice').textContent = text;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => byId('notice').textContent = '', 3000);
}

async function request(path, options) {
  const response = await fetch(path, options);
  if (response.status === 401) {
    location.replace('/login');
    throw new Error('Sign in again to continue.');
  }
  if (response.status === 404) throw new Error('No entry found. Try another dictionary.');
  if (!response.ok) throw new Error('Unable to load the dictionary. Please try again.');
  return response;
}

async function query(route, parameters, signal) {
  if (dictionary) parameters.dict = dictionary;
  return (await request(route + '?' + new URLSearchParams(parameters), {signal})).json();
}

byId('logout').onclick = async () => {
  try {
    await request('/session', {method: 'DELETE'});
    location.replace('/login');
  } catch {
    notify('Could not sign out. Please try again.');
  }
};
window.onpageshow = event => {
  if (event.persisted) location.reload();
};

function button(label, action) {
  const control = document.createElement('button');
  const span = document.createElement('span');
  span.textContent = label;
  control.append(span);
  control.onclick = action;
  return control;
}

function revealCurrent(container) {
  container.querySelector('[aria-current=true]')?.scrollIntoView({block: 'nearest', inline: 'nearest'});
}

function selectDictionary(name) {
  hidePreview();
  dictionary = name;
  localStorage.setItem('dictionary', name);
  for (const control of document.querySelectorAll('#sources button, #catalog button')) {
    control.setAttribute('aria-current', control.value === name);
  }
  revealCurrent(byId('sources'));
  closeMenus();
  const prefix = word.value.trim();
  if (prefix) search(false, suggestions.includes(current) ? current : prefix);
}

async function loadLibrary() {
  const {dictionaries} = await (await request('/dicts')).json();
  if (!dictionaries.some(d => d.name === dictionary)) dictionary = '';
  for (const d of [{name: '', title: 'All'}, ...dictionaries]) {
    const label = d.title?.trim() && d.title !== 'Title (No HTML code allowed)' ? d.title : d.name;
    const short = d.name && [...d.name].length <= 12 ? d.name : label;
    for (const id of ['sources', 'catalog']) {
      const control = button(id === 'sources' ? short : label, () => selectDictionary(d.name));
      control.value = d.name;
      control.title = label;
      if (id === 'catalog' && d.name) {
        const count = document.createElement('small');
        count.textContent = d.entries;
        control.append(count);
      }
      byId(id).append(control);
    }
  }
  selectDictionary(dictionary);
}

function showWords() {
  const recent = !word.value.trim();
  const words = recent ? [...visits].reverse() : [...suggestions];
  if (current && !words.includes(current) && !statusLine.textContent) words.unshift(current);
  byId('recent').hidden = !recent || !words.length;
  byId('words').replaceChildren(...words.map(label => {
    const control = button(label, () => {
      snapback = '';
      if (recent) openWord(label);
      else lookup(label);
    });
    control.setAttribute('aria-current', current === label);
    return control;
  }));
  byId('back').disabled = visit <= 0;
  byId('next').disabled = visit >= visits.length - 1;
  byId('return').hidden = !snapback;
  byId('clear').hidden = !word.value;
}

function display(text) {
  byId('empty').hidden = text !== '';
  byId('result').hidden = text !== null;
  byId('copy').hidden = text !== null;
  statusLine.textContent = text;
  article.scrollTop = 0;
}

// Reader paths are relative to the resource store for their own dictionary.
function resourceURL(section, item) {
  const path = item.path.split('/').map(encodeURIComponent).join('/');
  return '/res/' + encodeURIComponent(section.name) + '/' + path;
}

function playRecording(url, control) {
  audio?.pause();
  const clip = new Audio(url);
  audio = clip;
  control?.classList.add('playing');
  const reset = () => control?.classList.remove('playing');
  clip.onpause = clip.onended = reset;
  clip.play().catch(() => {
    reset();
    if (audio === clip) notify('This recording is unavailable.');
  });
}

function recordingLabel(section, item, index) {
  const file = item.path.toLowerCase();
  if (/(^|[/_])(uk|gb)([/_.]|$)/.test(file) || /^uk.*\.spx$/.test(file)) return 'UK';
  if (/(^|[/_])us([/_.]|$)/.test(file) || section.name === 'CALD4' && file.endsWith('.spx')) return 'US';
  if (item.label && item.label !== 'audio') return item.label;
  return section.audio.length === 1 ? '' : String(index + 1);
}

function pronunciation(section) {
  const group = document.createElement('span');
  group.className = 'pronunciation';
  const recordings = section.audio;
  if (section.pronunciation) {
    const ipa = document.createElement(recordings.length ? 'button' : 'span');
    ipa.textContent = '/' + section.pronunciation + '/';
    if (recordings.length) {
      ipa.className = 'phonetics';
      ipa.title = 'Play pronunciation';
      ipa.onclick = () => playRecording(resourceURL(section, recordings[0]), ipa);
    }
    group.append(ipa);
  }
  for (const [index, item] of recordings.entries()) {
    const label = recordingLabel(section, item, index);
    const control = button(label, () => playRecording(resourceURL(section, item), control));
    control.className = 'recording';
    control.prepend(byId('speaker').content.cloneNode(true));
    control.title = ['Play', label, 'pronunciation'].filter(Boolean).join(' ');
    control.setAttribute('aria-label', control.title);
    group.append(control);
  }
  return group;
}

const lightbox = byId('lightbox');
lightbox.onclick = () => lightbox.close();
lightbox.onclose = () => lightbox.querySelector('img').removeAttribute('src');

function illustrations(section) {
  const gallery = document.createElement('div');
  gallery.className = 'illustrations';
  for (const item of section.images) {
    const image = new Image();
    image.alt = item.label || current;
    image.loading = 'lazy';
    const open = document.createElement('button');
    open.title = 'Enlarge image';
    open.setAttribute('aria-label', 'Enlarge image of ' + image.alt);
    open.append(image);
    open.onclick = () => {
      hidePreview();
      const enlarged = lightbox.querySelector('img');
      enlarged.src = image.src;
      enlarged.alt = image.alt;
      lightbox.showModal();
    };
    image.onerror = () => open.remove();
    image.src = resourceURL(section, item);
    gallery.append(open);
  }
  return gallery;
}

// Hover previews stay text-only and never request illustrations or audio.
function renderReader(sections, parent) {
  const full = parent === definition;
  const multi = sections.length > 1;
  if (full && !multi) {
    byId('ipa').replaceChildren(pronunciation(sections[0]));
    byId('part').textContent = sections[0].part;
  }
  for (const section of sections) {
    const body = document.createElement('div');
    body.className = 'sense';
    if (multi) {
      if (!full && parent.firstChild) parent.append('\n\n');
      const label = document.createElement('strong');
      label.textContent = section.name;
      body.append(label, '\n');
      if (full && (section.pronunciation || section.audio.length)) {
        body.append(pronunciation(section));
        if (section.part) body.append('  ');
      } else if (section.pronunciation) {
        body.append('/' + section.pronunciation + '/  ');
      }
      if (section.part) body.append(section.part);
      if (section.part || section.pronunciation || full && section.audio.length) body.append('\n');
    }
    if (full && section.images.length) body.append(illustrations(section));
    for (const run of section.runs) {
      if (!run.link && !run.italic && !run.bold) {
        body.append(run.text);
        continue;
      }
      const span = document.createElement(run.link ? 'a' : 'span');
      if (run.link) {
        span.dataset.word = run.link;
        span.href = '#definition';
      }
      if (run.italic) span.classList.add('italic');
      if (run.bold) span.classList.add('bold');
      span.textContent = run.text;
      body.append(span);
    }
    parent.append(body);
  }
}

function renderOriginal(html) {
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
        follow(url.searchParams.get('word'));
      } else if (url.pathname.startsWith('/res/')) {
        playRecording(url.href);
      } else if (url.hash) {
        doc.getElementById(url.hash.slice(1))?.scrollIntoView();
      }
    });
  };
  frame.srcdoc = `<!doctype html><meta charset="utf-8"><style>
    body { margin: 0; display: flow-root; overflow-wrap: anywhere; color: #1f2329; font: ${fontSize}px/1.53 "Segoe UI", -apple-system, "DejaVu Sans", sans-serif }
    img, video { max-width: 100%; height: auto } a { color: #0f6cbd }
    h3 { font: 600 16px system-ui; color: #0f6cbd } hr { border: 0; border-top: 1px solid #dfe3e9; margin: 1.5em 0 }
  </style>` + html;
  definition.replaceChildren(frame);
}

async function lookup(label) {
  pending?.abort();
  pending = new AbortController();
  const {signal} = pending;
  hidePreview();
  observer?.disconnect();
  audio?.pause();
  definition.replaceChildren();
  current = label;
  display('Searching…');
  showWords();
  revealCurrent(byId('words'));
  try {
    let data = await query('/lookup', {word: label, format: original ? 'json' : 'reader'}, signal);
    if (signal.aborted) return;
    // Fall back to publisher HTML for entries the converter cannot represent.
    if (!original && !data.length) {
      data = await query('/lookup', {word: label, format: 'json'}, signal);
      if (signal.aborted) return;
    }
    byId('headword').textContent = label;
    byId('ipa').textContent = '';
    byId('part').textContent = '';
    if (Array.isArray(data)) renderReader(data, definition);
    else renderOriginal(data.html);
    if (visits[visit] !== label) {
      visits.splice(visit + 1, Infinity, label);
      if (visits.length > 50) visits.shift();
      visit = visits.length - 1;
    }
    display(null);
  } catch (error) {
    if (signal.aborted) return;
    display(error.message);
  }
  showWords();
  revealCurrent(byId('words'));
}

function search(live, exact = word.value.trim()) {
  clearTimeout(suggestTimer);
  suggesting?.abort();
  pending?.abort();
  hidePreview();
  observer?.disconnect();
  audio?.pause();
  const prefix = word.value.trim();
  suggestions = [];
  current = '';
  showWords();
  if (!prefix) {
    definition.replaceChildren();
    display('');
    return;
  }
  if (!live) lookup(exact);
  else display('Searching…');
  suggesting = new AbortController();
  const {signal} = suggesting;
  suggestTimer = setTimeout(async () => {
    try {
      const data = await query('/suggest', {prefix}, signal);
      if (!signal.aborted) suggestions = data.words;
    } catch {
      // Exact lookups remain available if suggestions fail.
    }
    if (signal.aborted) return;
    if (live) lookup(suggestions[0] || prefix);
    else showWords();
  }, live ? 220 : 0);
}

function openWord(label) {
  word.value = label;
  search(false);
}

function follow(label) {
  if (!label) return;
  snapback ||= current;
  openWord(label);
}

function move(delta) {
  if (!visits[visit + delta]) return;
  visit += delta;
  snapback = '';
  openWord(visits[visit]);
}

function zoom(delta) {
  fontSize = Math.max(12, Math.min(32, fontSize + delta));
  document.documentElement.style.setProperty('--size', fontSize + 'px');
  const body = definition.querySelector('iframe')?.contentDocument?.body;
  if (body) body.style.fontSize = fontSize + 'px';
}

word.form.onsubmit = event => {
  event.preventDefault();
  search(false);
};
word.oninput = event => {
  snapback = '';
  if (!event.isComposing) search(true);
};
word.oncompositionend = () => search(true);
byId('clear').onclick = () => {
  snapback = '';
  openWord('');
  word.focus();
};
byId('return').onclick = () => {
  const label = snapback;
  snapback = '';
  openWord(label);
};
byId('back').onclick = () => move(-1);
byId('next').onclick = () => move(1);
byId('smaller').onclick = () => zoom(-1);
byId('larger').onclick = () => zoom(1);

const menus = ['options', 'more'];
function closeMenus() {
  for (const id of menus) {
    const trigger = byId(id);
    trigger.setAttribute('aria-expanded', 'false');
    byId(trigger.getAttribute('aria-controls')).hidden = true;
  }
}

for (const id of menus) {
  const trigger = byId(id);
  trigger.onclick = () => {
    const menu = byId(trigger.getAttribute('aria-controls'));
    const show = menu.hidden;
    closeMenus();
    if (show) {
      hidePreview();
      menu.hidden = false;
      trigger.setAttribute('aria-expanded', 'true');
      revealCurrent(menu);
      if (trigger.matches(':focus-visible')) {
        menu.querySelector('[aria-current=true], button:not([hidden])')?.focus();
      }
    }
  };
}
document.addEventListener('pointerdown', event => {
  if (!event.target.closest('.menu, [aria-controls]')) closeMenus();
});

document.onkeydown = event => {
  if (event.isComposing || lightbox.open) return;
  const cmd = event.metaKey || event.ctrlKey;
  if (event.key === 'Escape') {
    const trigger = document.querySelector('[aria-expanded=true]');
    if (trigger) {
      closeMenus();
      trigger.focus();
    } else byId('clear').click();
  } else if (cmd && event.key === 'f') {
    word.focus();
    word.select();
  } else if (cmd && ['[', ']'].includes(event.key)) {
    move(event.key === '[' ? -1 : 1);
  } else if (event.target === word && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
    const i = suggestions.indexOf(current);
    const label = suggestions[Math.max(0, i + (event.key === 'ArrowUp' ? -1 : 1))];
    if (label) lookup(label);
  } else return;
  event.preventDefault();
};

byId('copy').onclick = async () => {
  closeMenus();
  const frame = definition.querySelector('iframe');
  try {
    const text = frame ? frame.contentDocument.body.innerText :
      Array.from(definition.children, section => {
        const copy = section.cloneNode(true);
        copy.querySelectorAll('.recording').forEach(button => button.remove());
        return copy.textContent;
      }).join('\n\n');
    await navigator.clipboard.writeText(text);
    notify('Definition copied');
  } catch {
    notify('Could not copy the definition.');
  }
};
byId('original').onclick = () => {
  original = !original;
  byId('original').setAttribute('aria-pressed', original);
  closeMenus();
  if (current) lookup(current);
};
byId('hover').setAttribute('aria-pressed', hover);
byId('hover').onclick = () => {
  hover = !hover;
  localStorage.setItem('hover', hover);
  byId('hover').setAttribute('aria-pressed', hover);
  closeMenus();
};

let dwellTimer, hovering;
function hidePreview() {
  clearTimeout(dwellTimer);
  hovering?.abort();
  preview.hidden = true;
}

function wordAt(x, y) {
  if (!Intl.Segmenter) return;
  const caret = document.caretPositionFromPoint?.(x, y);
  const range = caret ? null : document.caretRangeFromPoint?.(x, y);
  const node = caret?.offsetNode || range?.startContainer;
  const offset = caret?.offset ?? range?.startOffset;
  if (node?.nodeType !== Node.TEXT_NODE || !definition.contains(node)) return;
  const bounds = document.createRange();
  const segments = new Intl.Segmenter(undefined, {granularity: 'word'}).segment(node.data);
  for (const pos of [offset, offset - 1]) {
    if (pos < 0 || pos >= node.length) continue;
    const segment = segments.containing(pos);
    if (!segment?.isWordLike) continue;
    bounds.setStart(node, segment.index);
    bounds.setEnd(node, segment.index + segment.segment.length);
    if ([...bounds.getClientRects()].some(r => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)) {
      return segment.segment;
    }
  }
}

definition.onclick = event => {
  if (event.target.closest('button') || !getSelection().isCollapsed) return;
  event.preventDefault();
  follow(event.target.closest('a')?.dataset.word || wordAt(event.clientX, event.clientY));
};
definition.onpointermove = event => {
  hidePreview();
  if (!hover || event.target.closest('button') || event.buttons || event.pointerType === 'touch') return;
  const {clientX: x, clientY: y} = event;
  dwellTimer = setTimeout(async () => {
    const label = wordAt(x, y);
    if (!label) return;
    hovering = new AbortController();
    const {signal} = hovering;
    preview.querySelector('strong').textContent = label;
    preview.querySelector('span').textContent = dictionary || 'All';
    const excerpt = preview.querySelector('p');
    excerpt.textContent = 'Looking up…';
    preview.hidden = false;
    preview.style.left = Math.min(x + 14, innerWidth - preview.offsetWidth - 12) + 'px';
    preview.style.top = (y + 206 <= innerHeight ? y + 20 : Math.max(8, y - 196)) + 'px';
    try {
      const sections = await query('/lookup', {word: label, format: 'reader'}, signal);
      if (signal.aborted) return;
      const fragment = document.createDocumentFragment();
      renderReader(sections, fragment);
      excerpt.textContent = fragment.textContent || 'No text available.';
    } catch (error) {
      if (!signal.aborted) excerpt.textContent = error.message;
    }
  }, 450);
};
definition.onpointerleave = article.onscroll = window.onblur = hidePreview;
loadLibrary().catch(error => display(error.message));
