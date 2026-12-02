// The whole harness window. Everything shown here comes from the other computer, so it is
// only ever put on screen as text (textContent), never as HTML.
const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const $ = (id) => document.getElementById(id);
const call = (command, args = {}) => invoke('call', { command, args });

let chats = [];
let current = '';
let busy = false;
let live = null; // where the reply or output being received is written

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function say(error) {
  const text = String(error ?? '');
  $('error').textContent = text.startsWith('locked') ? 'Phantom is locked on the other computer. Unlock it there, then Refresh.' : text;
}

const chat = () => chats.find((c) => c.id === current);

function setBusy(on) {
  busy = on;
  for (const id of ['send', 'new', 'chats', 'refresh', 'forget']) $(id).disabled = on;
  $('stop').hidden = !on;
  for (const b of $('log').querySelectorAll('.card button')) b.disabled = on;
}

/** Run one action there. A reply that is a challenge replaces ours. */
async function act(command, args) {
  if (busy) return false;
  say('');
  setBusy(true);
  live = el('pre', { className: 'live' });
  $('log').append(live);
  let failed = null;
  try {
    const result = await call(command, args);
    if (result?.id) chats = chats.map((c) => (c.id === result.id ? result : c));
  } catch (e) {
    failed = e;
  }
  live = null;
  setBusy(false);
  // A refusal can leave something to answer, such as a new address on the target card.
  if (failed) await load(true);
  else render();
  if (failed) say(failed);
  return !failed;
}

function approvalCard(a) {
  const run = el('button', { type: 'button', className: 'go', textContent: 'Approve and run' });
  const reject = el('button', { type: 'button', textContent: 'Reject' });
  const card = el('div', { className: 'card' }, el('div', { textContent: 'Waiting for your approval' }), el('pre', { textContent: a.commandPreview }));
  if (a.riskReason) card.append(el('div', { className: 'who', textContent: a.riskReason }));

  // The same rules as on the computer itself: code that cannot be checked may run isolated
  // instead of being confirmed; anything destructive, flooding or guessing needs the word.
  const canIsolate = !!a.confirm && !a.confirmIsolated;
  const isolated = el('input', { type: 'checkbox', checked: !a.commandPreview.includes('://') });
  const typed = el('input', { autocomplete: 'off', spellcheck: false, ariaLabel: 'Type confirmed' });
  const why = el('label', {}, `${a.confirm ?? ''} Type confirmed to run it. `, typed);
  const update = () => {
    const asks = canIsolate && isolated.checked ? null : a.confirm;
    why.hidden = !asks;
    run.disabled = busy || (!!asks && typed.value.trim().toLowerCase() !== 'confirmed');
  };
  if (canIsolate) card.append(el('label', {}, isolated, ' Run isolated (no network, challenge folder only)'));
  card.append(why);
  typed.oninput = update;
  isolated.onchange = update;
  run.onclick = () =>
    act('decide', { id: current, approval: a.id, approve: true, confirm: typed.value, isolated: canIsolate ? isolated.checked : null });
  reject.onclick = () => act('decide', { id: current, approval: a.id, approve: false, confirm: '', isolated: null });
  card.append(el('div', { className: 'row' }, run, reject));
  update();
  return card;
}

function targetCard(c) {
  const v = c.verification;
  if (!v || !(v.drift || v.state === 'needed' || v.state === 'expired')) return null;
  const title = v.drift ? `A new address turned up: ${v.drift}` : v.state === 'expired' ? 'The permission has run out' : `Target: ${v.hosts.join(', ')}`;
  const answer = (body) => act('verify_target', { id: c.id, by: '', until: '', platform: '', isolated: false, ...body });
  const button = (textContent, onclick) => el('button', { type: 'button', textContent, onclick });
  const row = el('div', { className: 'row' });
  // Client and contest work need more detail: that is answered on the computer itself.
  if (c.kind !== 'engagement') row.append(button('Practice lab', () => answer({ answer: 'lab' })));
  row.append(button('No, or not sure', () => answer({ answer: 'no' })));
  return el(
    'div',
    { className: 'card' },
    el('div', { textContent: title }),
    el('div', { textContent: 'Is it yours, or do you have permission to test it? Nothing is sent until you answer.' }),
    row,
    el('div', { className: 'who', textContent: 'For client or contest work, answer on the computer running Phantom.' }),
  );
}

function render() {
  const select = $('chats');
  select.replaceChildren(...chats.map((c) => el('option', { value: c.id, textContent: c.name })));
  select.value = current;
  const c = chat();
  const log = $('log');
  log.replaceChildren();
  if (!c) return;
  const shown = new Set();
  for (const m of c.messages) {
    const box = el('div', { className: `msg ${m.role}`, textContent: m.text });
    if (m.modelLabel && m.role === 'agent') box.prepend(el('div', { className: 'who', textContent: m.modelLabel }));
    log.append(box);
    if (m.approval?.status === 'pending') {
      shown.add(m.approval.id);
      log.append(approvalCard(m.approval));
    } else if (m.approval?.resultSummary) {
      log.append(el('div', { className: 'msg system', textContent: `${m.approval.commandPreview}\n${m.approval.resultSummary}` }));
    }
  }
  // Steps waiting in the plan, which the computer shows in its own tab.
  for (const e of c.experiments ?? []) {
    if (e.status === 'pending' && !shown.has(e.id)) {
      log.append(approvalCard({ ...e, commandPreview: e.command, riskReason: [e.purpose, e.warning].filter(Boolean).join(' · ') }));
    }
  }
  const target = targetCard(c);
  if (target) log.append(target);
  log.scrollTop = log.scrollHeight;
}

/** Fetch the chats again, keeping the open one. */
async function load(quiet = false) {
  try {
    const state = await call('workspace');
    chats = state.challenges;
    if (!chats.some((c) => c.id === current)) current = state.activeChallengeId;
    render();
    if (!quiet) say('');
  } catch (e) {
    say(e);
  }
}

async function show() {
  const host = await invoke('paired');
  $('pairing').hidden = !!host;
  $('app').hidden = !host;
  if (host) await load();
}

$('pairing').onsubmit = async (event) => {
  event.preventDefault();
  $('pair-error').textContent = 'Connecting...';
  try {
    await invoke('pair', { host: $('host').value, code: $('code').value });
    $('code').value = '';
    $('pair-error').textContent = '';
    await show();
  } catch (e) {
    $('pair-error').textContent = String(e);
  }
};

$('ask').onsubmit = async (event) => {
  event.preventDefault();
  const prompt = $('prompt').value.trim();
  if (!prompt || busy || !current) return;
  $('prompt').value = '';
  $('log').append(el('div', { className: 'msg operator', textContent: prompt }));
  const sent = await act('ask', { id: current, model: $('model').value, prompt, image: null, web: false, spoken: false });
  if (!sent) $('prompt').value = prompt;
};

$('prompt').onkeydown = (e) => {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    $('ask').requestSubmit();
  }
};

$('chats').onchange = (e) => {
  current = e.target.value;
  say('');
  render();
};

$('new').onclick = async () => {
  say('');
  try {
    // Names must be new: the time makes it so.
    const name = `From the harness ${new Date().toLocaleString()}`;
    const made = await call('create_challenge', { name, category: 'misc', target: '', statement: '' });
    current = made.id;
    chats = made.state.challenges;
    render();
  } catch (e) {
    say(e);
  }
};

$('refresh').onclick = () => load();
$('stop').onclick = () => call('stop').catch(say);
$('forget').onclick = async () => {
  await invoke('forget').catch(say);
  chats = [];
  current = '';
  await show();
};

for (const name of ['reply', 'output']) {
  listen(name, ({ payload }) => {
    if (!live || payload.id !== current) return;
    live.textContent = (live.textContent + payload.text).slice(-20000);
    $('log').scrollTop = $('log').scrollHeight;
  });
}

show();
