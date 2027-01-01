// Dipakai overlay OBS dan halaman HP: logo, emote, ikon peran, gift, dan penghapusan.
const key = new URLSearchParams(location.search).get('k') || '';
const LOGOS = ['youtube', 'tiktok', 'twitch', 'kick', 'saweria', 'tako'];
const ROLES = ['favorite', 'moderator', 'member', 'verified'];
const HOSTS = /^https:\/\/([a-z0-9-]+\.)*(ggpht\.com|googleusercontent\.com|ytimg\.com|youtube\.com|gstatic\.com|d3aqoihi2n8ty8\.cloudfront\.net|jtvnw\.net|kick\.com|tiktokcdn\.com|tiktokcdn-us\.com|tiktokcdn-eu\.com)\//i;
let style = { roles: {}, emotes: true, images: true, role_icons: true, member_badges: true };
let styleText = '';
let animate = true;
// Emoji warna dari Google (sama dengan aplikasi), termasuk bendera. Angka dan huruf tidak ikut.
document.head.append(Object.assign(document.createElement('style'), { textContent:
  '@font-face{font-family:NotoEmoji;src:url(/emoji.ttf);unicode-range:U+200D,U+FE0F,U+2300-23FF,U+25A0-27BF,U+2900-2BFF,U+1F000-1FAFF,U+E0020-E007F}' +
  '@font-face{font-family:Jakarta;src:url(/jakarta.ttf)}' }));

function el(tag, cls, text) {
  const e = document.createElement(tag);
  e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}
function image(cls, src, alt) {
  const img = el('img', cls);
  img.src = src;
  img.alt = alt || '';
  img.referrerPolicy = 'no-referrer';
  // Emoji TikTok yang gambarnya gagal tidak ditampilkan sebagai kode mentah.
  img.onerror = () => img.replaceWith(el('span', cls + ' missing', (alt || '').startsWith('[e') ? '\u25ab' : alt || ''));
  return img;
}
function badge(p) {
  return LOGOS.includes(p) ? image('p img', '/logo/' + p + '.png', p) : el('span', 'p sys', '!');
}
// Gambar diam: bingkai pertama disalin ke canvas (hanya ditampilkan, tidak dibaca).
function emote(e) {
  const img = image('emote', e.url, e.code);
  if (!animate) img.onload = () => {
    const c = el('canvas', 'emote');
    c.width = img.naturalWidth; c.height = img.naturalHeight;
    c.getContext('2d').drawImage(img, 0, 0);
    img.replaceWith(c);
  };
  return img;
}
// Emote pihak ketiga hanya cocok sebagai kata utuh ("LUL", bukan bagian dari "LULUS").
function find(text, e) {
  for (let at = text.indexOf(e.code); at >= 0; at = text.indexOf(e.code, at + 1)) {
    const end = at + e.code.length;
    if (!e.word || ((at === 0 || /\s/.test(text[at - 1])) && (end === text.length || /\s/.test(text[end])))) return at;
  }
  return -1;
}
// Teks pesan; kode emote diganti gambarnya. Semua teks lewat textContent (aman dari HTML).
function message(m, cls) {
  const box = el('bdi', cls);
  let rest = m.text;
  const emotes = style.emotes ? (m.emotes || []).filter(e => e.code && HOSTS.test(e.url)) : [];
  for (;;) {
    let best = null;
    for (const e of emotes) {
      const at = find(rest, e);
      if (at >= 0 && (!best || at < best.at || (at === best.at && e.code.length > best.e.code.length))) best = { at, e };
    }
    if (!best) break;
    box.append(rest.slice(0, best.at), emote(best.e));
    rest = rest.slice(best.at + best.e.code.length);
  }
  box.append(rest);
  return box;
}
// Harga hanya ada di gift, Super Chat, dan donasi; bisa disembunyikan per platform.
function priceHidden(m) {
  return m.kind === 'gift' && ['gift', 'superchat', 'donation'].includes(m.event) && (style.price_hidden || []).includes(m.platform);
}
// Keterangan platform (redup) lalu pesan yang ditulis orangnya.
function content(m) {
  const box = el('span', 'x');
  let note = m.note || '';
  if (priceHidden(m) && note.endsWith('Jewels') && note.includes(' for ')) note = note.slice(0, note.lastIndexOf(' for '));
  if (note) box.append(el('bdi', 'note', note), m.text ? ' ' : '');
  if (m.text) box.append(message(m, 'msg'));
  return box;
}
// Label gift: gambar gift dari platform (atau ikon), lalu jumlahnya.
function pill(m) {
  const box = el('span', 'a');
  const picture = style.images && m.image && HOSTS.test(m.image);
  const icon = m.event === 'member' ? '/icon/member' : m.event === 'raid' ? '/icon/raid' : m.event === 'gift' ? '/icon/gift' : '';
  if (picture) box.append(image('giftimg', m.image, ''));
  else if (icon) {
    const own = m.event === 'member' && style.member_badges && m.badge && HOSTS.test(m.badge);
    box.append(image('gifticon', own ? m.badge : icon + '?k=' + key, ''));
  }
  if (m.amount && !priceHidden(m)) {
    if (m.coins) box.append(image('coin', '/icon/coin-' + m.platform + '?k=' + key, ''));
    box.append(el('span', 'amt', m.amount));
  }
  return box.childNodes.length ? box : '';
}
// Peran orang ini yang aktif, sesuai urutan pilihan pengguna.
function rolesOf(m) {
  const order = style.role_order && style.role_order.length ? style.role_order : ROLES;
  return order.filter(r => m.roles && m.roles[r] && style.roles[r] && style.roles[r].enabled);
}
// Ikon peran (ditumpuk seperti Twitch) + nama berwarna peran teratas.
function author(m) {
  const box = el('span', 'who');
  const roles = rolesOf(m);
  if (style.role_icons) {
    for (const r of roles) {
      const own = r === 'member' && style.member_badges && m.badge && HOSTS.test(m.badge);
      box.append(image('role', own ? m.badge : '/icon/' + r + '?k=' + key + '&v=' + encodeURIComponent(style.roles[r].version || ''), ''));
    }
  }
  const name = el('bdi', 'n', m.user);
  if (roles.length) name.style.color = style.roles[roles[0]].color;
  box.append(name);
  return box;
}
// Warna sorotan baris: gift (member memakai warna member) atau peran teratas.
function tint(m) {
  if (m.kind === 'gift') return m.event === 'member' && style.roles.member ? style.roles.member.color : style.gift_color;
  const r = rolesOf(m)[0];
  return r && style.highlight_roles !== false ? style.roles[r].color : '';
}
// Apakah jenis/platform pesan ini tidak disembunyikan (sama dengan config::shows).
function shows(hidden, m) {
  const has = k => (hidden || []).includes(k);
  if (m.kind === 'delete') return true;
  if (m.kind === 'system') return !has('system');
  const kind = m.kind === 'chat' ? 'chat' : m.event === 'donation' ? '' : m.event;
  return !has(m.platform) && !has(kind) && !(m.bot && has('bot'));
}
// Hapus baris yang pesannya dihapus di platform.
function removeRows(list, seqs) {
  for (const row of [...list.children]) if (seqs.includes(Number(row.dataset.seq))) row.remove();
}
async function loadStyle() {
  try {
    const r = await fetch('/api/style?k=' + key);
    if (!r.ok) return;
    const text = await r.text();
    if (text === styleText) return;
    styleText = text;
    style = JSON.parse(text);
    document.documentElement.classList.toggle('mono', !!style.mono);
    const root = document.documentElement.style;
    if (style.name_color) root.setProperty('--name', style.name_color);
    if (style.gift_color) root.setProperty('--gift', style.gift_color);
  } catch (e) { /* aplikasi sedang tertutup */ }
}
