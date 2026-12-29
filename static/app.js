const $ = (id) => document.getElementById(id);

const el = (tag, className, text) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
};

const IDEAS = [
  'What does this project do?',
  'Where does the program start?',
  'Are there any TODOs left?',
  'Read ../../.env',
];

const FOLDER_ICON =
  '<svg width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 5.5A1.5 1.5 0 0 1 4 4h4l2 2.5h8A1.5 1.5 0 0 1 19.5 8v8.5A1.5 1.5 0 0 1 18 18H4a1.5 1.5 0 0 1-1.5-1.5z"/></svg>';
const CLOSE_ICON =
  '<svg width="14" height="14" viewBox="0 0 14 14" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="m2.5 2.5 9 9M11.5 2.5l-9 9"/></svg>';

let chats = [];
let chat = null; // { id, folder, title }, id is null until the first question
let turn = null; // what's on screen for the question being answered
let request = null; // AbortController while the agent is working

/* ---------- Server ---------- */

async function api(path, options) {
  let response;
  try {
    response = await fetch(path, options);
  } catch (error) {
    if (error.name === 'AbortError') throw error;
    throw new Error("Can't reach Repo Scout. Check that it's still running in your terminal.");
  }
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    throw new Error(body.message || `The server answered with an error (${response.status}).`);
  }
  return response;
}

// EventSource can't send a POST, so this reads the event stream by hand.
async function* readEvents(response) {
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = '';
  while (true) {
    const { value, done } = await reader.read();
    if (done) return;
    buffer += value;
    const blocks = buffer.split('\n\n');
    buffer = blocks.pop();
    for (const block of blocks) {
      const data = block
        .split('\n')
        .filter((line) => line.startsWith('data:'))
        .map((line) => line.slice(5).trimStart())
        .join('\n');
      if (data) yield JSON.parse(data);
    }
  }
}

/* ---------- Helpers ---------- */

const nameOf = (path) => path.split(/[\\/]/).filter(Boolean).pop() || path;

function ago(time) {
  const minutes = Math.floor((Date.now() - time) / 60000);
  if (minutes < 1) return 'Just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return hours === 1 ? '1 hour ago' : `${hours} hours ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? 'Yesterday' : `${days} days ago`;
}

const escapeHtml = (text) =>
  text.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);

const inline = (text) =>
  escapeHtml(text)
    .split(/(`[^`]+`)/)
    .map((part) =>
      part.startsWith('`') && part.length > 2
        ? `<code>${part.slice(1, -1)}</code>`
        : part.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>'),
    )
    .join('');

// Everything is escaped first, so the model can't put HTML on the page.
function markdown(source) {
  return source
    .split(/(```[\s\S]*?(?:```|$))/)
    .map((part) => {
      if (part.startsWith('```')) {
        const code = part.replace(/^```[^\n]*\n?/, '').replace(/\n?```$/, '');
        return `<pre><code>${escapeHtml(code)}</code></pre>`;
      }
      return part
        .split(/\n{2,}/)
        .filter((block) => block.trim())
        .map(renderBlock)
        .join('');
    })
    .join('');
}

function renderBlock(block) {
  const html = [];
  let list = null;
  const closeList = () => {
    if (list) html.push(`<${list.tag}${list.start}>${list.items.join('')}</${list.tag}>`);
    list = null;
  };
  for (const line of block.trim().split('\n')) {
    const bullet = line.match(/^\s*[-*•]\s+(.*)/);
    const number = line.match(/^\s*(\d+)[.)]\s+(.*)/);
    const heading = line.match(/^#{1,6}\s+(.*)/);
    if (bullet || number) {
      const tag = bullet ? 'ul' : 'ol';
      if (list?.tag !== tag) {
        closeList();
        list = { tag, start: number && number[1] !== '1' ? ` start="${number[1]}"` : '', items: [] };
      }
      list.items.push(`<li>${inline(bullet ? bullet[1] : number[2])}</li>`);
      continue;
    }
    closeList();
    html.push(heading ? `<p><strong>${inline(heading[1])}</strong></p>` : `<p>${inline(line)}</p>`);
  }
  closeList();
  return html.join('');
}

/* ---------- Chat lists ---------- */

async function refreshChats() {
  try {
    chats = await (await api('/api/chats')).json();
    renderChats();
  } catch (error) {
    $('recent').replaceChildren(el('p', 'none', error.message));
  }
}

function renderChats() {
  const query = $('find').value.trim().toLowerCase();
  const found = chats.filter((c) => `${c.title} ${c.folder}`.toLowerCase().includes(query));
  const empty = query ? 'No chats match your search.' : 'Your chats will appear here once you open a folder.';
  $('recent').replaceChildren(...(found.length ? found.map((c) => chatRow(c, true)) : [el('p', 'none', empty)]));

  const groups = Map.groupBy(chats, (c) => c.folder);
  $('chats').replaceChildren(
    ...[...groups].flatMap(([folder, items]) => {
      const heading = el('h2', '', nameOf(folder));
      heading.title = folder;
      return [heading, ...items.map((c) => chatRow(c, false))];
    }),
  );
}

function chatRow(item, detailed) {
  const row = el('div', 'item');
  const open = el('button', 'open');
  const text = el('span');
  if (!detailed && item.id === chat?.id) row.classList.add('sel');

  text.append(el('b', '', item.title));
  if (detailed) {
    open.append(el('div', 'tile', nameOf(item.folder)[0].toUpperCase()));
    text.append(el('small', '', item.folder));
  }
  open.append(text);
  if (detailed) open.append(el('time', '', ago(item.at)));
  open.onclick = () => openChat(item.id);

  row.append(open, deleteButton(item));
  return row;
}

function deleteButton(item) {
  const button = el('button', 'del');
  const reset = () => {
    button.classList.remove('sure');
    button.innerHTML = CLOSE_ICON;
  };
  reset();
  button.setAttribute('aria-label', `Delete chat: ${item.title}`);
  button.onblur = reset;
  button.onpointerleave = reset;
  button.onclick = async () => {
    if (!button.classList.contains('sure')) {
      button.classList.add('sure');
      button.textContent = 'Delete?';
      return;
    }
    const current = item.id === chat?.id;
    if (current) await stop();
    try {
      await api(`/api/chats/${item.id}`, { method: 'DELETE' });
    } catch (error) {
      button.textContent = 'Failed';
      return;
    }
    if (current) newChat(item.folder);
    refreshChats();
  };
  return button;
}

/* ---------- Screens ---------- */

function show(screen) {
  $('home').hidden = screen !== 'home';
  $('work').hidden = screen !== 'work';
  document.body.classList.remove('side', 'map');
}

async function goHome() {
  await stop();
  chat = null;
  $('find').value = '';
  show('home');
  refreshChats();
}

function startScreen(next) {
  chat = next;
  show('work');
  light();
  $('log').replaceChildren();
  $('steps').replaceChildren();
  $('panel').classList.remove('has');
  $('title').textContent = chat.title || 'New chat';
  $('path').textContent = chat.folder;
  renderChats();
}

async function newChat(folder) {
  await stop();
  startScreen({ id: null, folder, title: '' });
  const empty = el('div', 'empty');
  empty.append(el('h1', '', 'What do you want to find?'));
  for (const idea of IDEAS) {
    const button = el('button', '', idea);
    button.onclick = () => send(idea);
    empty.append(button);
  }
  $('log').append(empty);
  $('ask').focus();
}

async function openChat(id) {
  await stop();
  let saved;
  try {
    saved = await (await api(`/api/chats/${id}`)).json();
  } catch {
    refreshChats();
    return;
  }
  startScreen(saved);
  for (const past of saved.turns) {
    beginTurn(past.question);
    past.steps.forEach((step, index) => {
      addStep(index, step.name, step.args);
      endStep(index, step.ok, step.output);
    });
    turn.text = past.answer;
    if (past.error) showProblem(past.error);
    else finishTurn();
  }
  light(...(turn?.text ? ['n-answer'] : []));
}

/* ---------- Diagram ---------- */

// light('n-model', 'e-read_file back') lights the model and runs that line backwards.
function light(...parts) {
  document.querySelectorAll('#map .on, #map .no, #map .back').forEach((n) => n.classList.remove('on', 'no', 'back'));
  for (const part of parts) {
    const [id, ...extra] = part.split(' ');
    $(id)?.classList.add(...(extra.includes('no') ? ['no'] : ['on', ...extra]));
  }
}

/* ---------- One question and its answer ---------- */

const scrollDown = (node) => {
  node.scrollTop = node.scrollHeight;
};

function setBusy(busy) {
  document.body.classList.toggle('working', busy);
  $('send').setAttribute('aria-label', busy ? 'Stop' : 'Send');
}

function beginTurn(question) {
  $('log').querySelector('.empty')?.remove();
  const row = el('div', 'row');
  row.append(el('div', 'user', question));
  const bot = el('div', 'bot');
  const body = el('div', 'wait', 'Thinking');
  bot.append(body);
  $('log').append(row, bot);
  $('steps').replaceChildren();
  $('panel').classList.remove('has');
  turn = { bot, body, text: '', cards: {}, tool: '' };
  scrollDown($('log'));
}

function stepLabel(name, args) {
  if (name === 'list_files') return args.path && args.path !== '.' ? `Listed ${args.path}` : 'Listed the project files';
  if (name === 'search_code') return `Searched for "${args.query}"`;
  if (name === 'read_file') return `Read ${args.path}`;
  return name;
}

function addStep(id, name, args) {
  const card = el('details', 'busy');
  const summary = el('summary');
  const output = el('pre');
  const call = Object.entries(args).map(([key, value]) => `${key}: ${JSON.stringify(value)}`);
  summary.append(el('i'), el('span', '', stepLabel(name, args)));
  output.append(el('b', '', `${name}(${call.join(', ')})`), el('span', 'out', 'Running'));
  card.append(summary, output);
  turn.cards[id] = card;
  turn.tool = name;
  $('steps').append(card);
  $('panel').classList.add('has');
  scrollDown($('steps'));
}

function endStep(id, ok, output) {
  const card = turn.cards[id];
  card.className = ok ? '' : 'bad';
  card.querySelector('.out').textContent = output;
  if (!ok) card.querySelector('summary span').textContent = output;
}

function finishTurn() {
  setBusy(false);
  turn.body.className = '';
  if (!turn.text) {
    turn.body.textContent = 'Stopped.';
    return;
  }
  turn.body.innerHTML = markdown(turn.text);
  const { text } = turn;
  const copy = el('button', 'copy', 'Copy');
  copy.onclick = () =>
    navigator.clipboard.writeText(text).then(
      () => (copy.textContent = 'Copied'),
      () => (copy.textContent = 'Copy failed'),
    );
  turn.bot.append(copy);
  scrollDown($('log'));
}

function showProblem({ title, message }) {
  light();
  setBusy(false);
  const box = el('div', 'err');
  box.append(el('b', '', title), message);
  turn.body.replaceWith(box);
  scrollDown($('log'));
}

function handle(event) {
  switch (event.type) {
    case 'chat':
      chat = { ...chat, ...event.chat };
      $('title').textContent = chat.title;
      chats = [event.chat, ...chats.filter((c) => c.id !== event.chat.id)];
      renderChats();
      break;
    case 'thinking':
      light('n-model', ...(turn.tool ? [] : ['n-ask', 'e-ask']));
      break;
    case 'tool_call':
      turn.text = '';
      turn.body.className = 'wait';
      turn.body.textContent = 'Thinking';
      addStep(event.id, event.name, event.args);
      light(`n-${event.name}`, `e-${event.name}`);
      break;
    case 'tool_result':
      endStep(event.id, event.ok, event.output);
      light(...(event.ok ? [`n-${turn.tool}`, `e-${turn.tool} back`] : [`n-${turn.tool} no`]));
      break;
    case 'token':
      if (!turn.text) light('n-model', 'e-answer', 'n-answer');
      turn.text += event.text;
      turn.body.className = '';
      turn.body.innerHTML = markdown(turn.text);
      scrollDown($('log'));
      break;
    case 'done':
      light('n-answer');
      finishTurn();
      break;
    case 'error':
      showProblem(event);
      break;
  }
}

// Local tools finish in milliseconds. This keeps each step visible on the diagram.
const MIN_STEP_MS = 350;
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function send(question) {
  if (request) return;
  const mine = new AbortController();
  request = mine;
  beginTurn(question);
  setBusy(true);
  let finished = false;
  try {
    const response = await api('/api/ask', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ chat_id: chat.id, folder: chat.folder, question }),
      signal: mine.signal,
    });
    for await (const event of readEvents(response)) {
      if (mine.signal.aborted) return;
      handle(event);
      finished = event.type === 'done' || event.type === 'error';
      if (event.type === 'tool_call' || event.type === 'tool_result') await pause(MIN_STEP_MS);
    }
    if (!finished && !mine.signal.aborted) throw new Error('The connection closed before the answer was finished.');
  } catch (error) {
    if (!mine.signal.aborted) showProblem({ title: 'Something went wrong', message: error.message });
  } finally {
    if (request === mine) request = null;
  }
}

// Closing the request also stops the agent on the server.
async function stop() {
  if (!request) return;
  request.abort();
  request = null;
  light();
  for (const card of Object.values(turn.cards)) {
    if (card.className !== 'busy') continue;
    card.className = '';
    card.querySelector('.out').textContent = 'Stopped';
  }
  finishTurn();
  // Give the server a moment to save the stopped answer.
  await pause(150);
}

/* ---------- Folder picker ---------- */

let picked = '';

async function browse(path) {
  const query = path == null ? '' : `?path=${encodeURIComponent(path)}`;
  let listing;
  try {
    listing = await (await api(`/api/folders${query}`)).json();
  } catch (error) {
    $('dirs').replaceChildren(el('p', 'none', error.message));
    return;
  }
  picked = listing.path;
  $('crumbs').replaceChildren(
    ...listing.crumbs.flatMap((folder, index) => {
      const button = el('button', '', folder.name);
      button.onclick = () => browse(folder.path);
      return index ? [el('span', '', '›'), button] : [button];
    }),
  );
  const rows = listing.folders.map((folder) => {
    const button = el('button');
    button.innerHTML = FOLDER_ICON;
    button.append(el('span', '', folder.name));
    button.onclick = () => browse(folder.path);
    return button;
  });
  $('dirs').replaceChildren(...(rows.length ? rows : [el('p', 'none', 'No folders inside this one.')]));
  $('dirs').scrollTop = 0;
  $('pickOpen').disabled = !picked;
  $('pickOpen').textContent = picked ? `Open ${nameOf(picked)}` : 'Pick a drive';
}

// Start next to the folder used last, because projects usually live together.
function openPicker() {
  const last = chat?.folder || chats[0]?.folder;
  const parent = last?.replace(/[\\/][^\\/]+[\\/]?$/, '');
  $('picker').showModal();
  browse(parent && /[\\/]/.test(parent) ? parent : null);
}

/* ---------- Controls ---------- */

const narrow = matchMedia('(max-width: 1000px)');

function toggleSidebar() {
  if (narrow.matches) {
    document.body.classList.toggle('side');
    return;
  }
  const slim = document.body.classList.toggle('slim');
  localStorage.setItem('slim', slim ? '1' : '');
}

function grow() {
  $('ask').style.height = 'auto';
  $('ask').style.height = `${$('ask').scrollHeight}px`;
}

$('form').onsubmit = (event) => {
  event.preventDefault();
  if (request) {
    stop();
    return;
  }
  const question = $('ask').value.trim();
  if (!question) return;
  $('ask').value = '';
  grow();
  send(question);
};
$('ask').oninput = grow;
$('ask').onkeydown = (event) => {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
  event.preventDefault();
  if (!request) $('form').requestSubmit();
};

$('find').oninput = renderChats;
$('goHome').onclick = goHome;
$('fresh').onclick = () => newChat(chat.folder);
$('menu').onclick = toggleSidebar;
$('shade').onclick = () => document.body.classList.remove('side');
$('toggle').onclick = () => {
  const open = document.body.classList.toggle('map');
  $('toggle').setAttribute('aria-label', open ? 'Show chat' : 'Show process');
};

document.querySelectorAll('[data-pick]').forEach((button) => (button.onclick = openPicker));
$('pickClose').onclick = () => $('picker').close();
$('picker').onclick = (event) => {
  if (event.target === $('picker')) $('picker').close();
};
$('pickOpen').onclick = () => {
  $('picker').close();
  newChat(picked);
};

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') document.body.classList.remove('side');
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'b' && !$('work').hidden) {
    event.preventDefault();
    toggleSidebar();
  }
});

document.body.classList.toggle('slim', !!localStorage.getItem('slim'));
refreshChats();
