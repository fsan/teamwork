(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const els = {
    sidebar: $('sidebar'),
    settingsBtn: $('settingsBtn'),
    connStatus: $('connStatus'),
    errorBanner: $('errorBanner'),
    searchInput: $('searchInput'),
    chatList: $('chatList'),
    backendLabel: $('backendLabel'),
    chatCount: $('chatCount'),
    emptyState: $('emptyState'),
    chatView: $('chatView'),
    backBtn: $('backBtn'),
    chatAvatar: $('chatAvatar'),
    chatTitle: $('chatTitle'),
    statusPill: $('statusPill'),
    chatMeta: $('chatMeta'),
    chatBanner: $('chatBanner'),
    messages: $('messages'),
    livePanel: $('livePanel'),
    liveTitle: $('liveTitle'),
    liveText: $('liveText'),
    keyBar: $('keyBar'),
    composer: $('composer'),
    imageInput: $('imageInput'),
    attachPreview: $('attachPreview'),
    messageInput: $('messageInput'),
    pauseBtn: $('pauseBtn'),
    cancelBtn: $('cancelBtn'),
    sendBtn: $('sendBtn'),
    composerHint: $('composerHint'),
    teamView: $('teamView'),
    teamBar: $('teamBar'),
    teamPanes: $('teamPanes'),
    newTeamModal: $('newTeamModal'),
    newTeamForm: $('newTeamForm'),
    ntTemplateSelect: $('ntTemplateSelect'),
    ntTemplateLoad: $('ntTemplateLoad'),
    ntTemplateSave: $('ntTemplateSave'),
    ntTemplateDelete: $('ntTemplateDelete'),
    ntName: $('ntName'),
    ntWorkspace: $('ntWorkspace'),
    ntWorkspaceLabel: $('ntWorkspaceLabel'),
    ntWorkspaceLabelWrap: $('ntWorkspaceLabelWrap'),
    ntCwd: $('ntCwd'),
    ntProvider: $('ntProvider'),
    ntModel: $('ntModel'),
    ntNetworkPolicy: $('ntNetworkPolicy'),
    ntAllowWrap: $('ntAllowWrap'),
    ntAllow: $('ntAllow'),
    ntSkills: $('ntSkills'),
    ntSkillUpload: $('ntSkillUpload'),
    ntSkillSave: $('ntSkillSave'),
    ntSkillUploadStatus: $('ntSkillUploadStatus'),
    ntAllowSkillTools: $('ntAllowSkillTools'),
    ntAddAgent: $('ntAddAgent'),
    ntAddCount: $('ntAddCount'),
    ntMemberCount: $('ntMemberCount'),
    teamAgentRows: $('teamAgentRows'),
    ntSubmit: $('ntSubmit'),
    newTeamError: $('newTeamError'),
    newChatModal: $('newChatModal'),
    newChatForm: $('newChatForm'),
    ncTemplateSelect: $('ncTemplateSelect'),
    ncTemplateLoad: $('ncTemplateLoad'),
    ncTemplateSave: $('ncTemplateSave'),
    ncTemplateDelete: $('ncTemplateDelete'),
    ncTitle: $('ncTitle'),
    ncWorkspace: $('ncWorkspace'),
    ncWorkspaceLabel: $('ncWorkspaceLabel'),
    ncWorkspaceLabelWrap: $('ncWorkspaceLabelWrap'),
    ncCwd: $('ncCwd'),
    ncProvider: $('ncProvider'),
    ncModel: $('ncModel'),
    ncNetworkPolicy: $('ncNetworkPolicy'),
    ncAllowWrap: $('ncAllowWrap'),
    ncAllow: $('ncAllow'),
    ncSkills: $('ncSkills'),
    ncSkillUpload: $('ncSkillUpload'),
    ncSkillSave: $('ncSkillSave'),
    ncSkillUploadStatus: $('ncSkillUploadStatus'),
    ncAllowSkillTools: $('ncAllowSkillTools'),
    ncAgentName: $('ncAgentName'),
    ncSystemPrompt: $('ncSystemPrompt'),
    ncSubmit: $('ncSubmit'),
    newChatError: $('newChatError'),
    networkModal: $('networkModal'),
    networkLogBody: $('networkLogBody'),
    networkInfo: $('networkInfo'),
    netAllowWrap: $('netAllowWrap'),
    netAllow: $('netAllow'),
    networkError: $('networkError'),
    saveNetworkBtn: $('saveNetworkBtn'),
    refreshLogBtn: $('refreshLogBtn'),
    terminalModal: $('terminalModal'),
    terminalText: $('terminalText'),
    terminalError: $('terminalError'),
    renameModal: $('renameModal'),
    renameForm: $('renameForm'),
    renameInput: $('renameInput'),
    workspaceMenu: $('workspaceMenu'),
    usageModal: $('usageModal'),
    usageTitle: $('usageTitle'),
    usageRange: $('usageRange'),
    usageRefreshBtn: $('usageRefreshBtn'),
    usageExportCsv: $('usageExportCsv'),
    usageExportJson: $('usageExportJson'),
    usageError: $('usageError'),
    usageTotals: $('usageTotals'),
    usagePlot: $('usagePlot'),
    usagePlotMeta: $('usagePlotMeta'),
    usageLegend: $('usageLegend'),
    usageAgentsBody: $('usageAgentsBody'),
    usageSeriesBody: $('usageSeriesBody'),
    settingsModal: $('settingsModal'),
    settingsForm: $('settingsForm'),
    settingsProvider: $('settingsProvider'),
    settingsModel: $('settingsModel'),
    settingsCwd: $('settingsCwd'),
    settingsNetworkPolicy: $('settingsNetworkPolicy'),
    settingsAllowWrap: $('settingsAllowWrap'),
    settingsAllow: $('settingsAllow'),
    settingsSaveBtn: $('settingsSaveBtn'),
    settingsSkillsList: $('settingsSkillsList'),
    settingsSkillUpload: $('settingsSkillUpload'),
    settingsSkillStatus: $('settingsSkillStatus'),
    settingsError: $('settingsError'),
    toasts: $('toasts'),
  };

  let state = {
    connected: false,
    error: null,
    herdr_version: null,
    workspaces: [],
    chats: [],
    network_backend: 'egress-proxy',
  };
  let modelsInfo = { default_provider: '', default_model: '', providers: [] };
  let selectedId = localStorage.getItem('herdr-chat-selected') || null;
  let selectedMessages = [];
  let lastFetchedRevision = {};
  let currentMessagesRevision = null;
  let terminalTimer = null;
  let blockedTerminalFetchedFor = null;
  let searchQuery = '';
  const collapsedWorkspaces = new Set(JSON.parse(localStorage.getItem('herdr-chat-collapsed') || '[]'));
  let networkModalChatId = null;
  let terminalModalChatId = null;
  const teamMessages = new Map();
  const teamRevisions = new Map();
  const teamLoading = new Set();
  let teamLayoutByTeam = {};
  try {
    teamLayoutByTeam = JSON.parse(localStorage.getItem('herdr-chat-team-layout') || '{}') || {};
  } catch {
    teamLayoutByTeam = {};
  }
  try {
    const legacyHidden = JSON.parse(localStorage.getItem('herdr-chat-team-hidden') || '{}') || {};
    for (const [teamId, ids] of Object.entries(legacyHidden)) {
      if (!teamLayoutByTeam[teamId] && Array.isArray(ids)) {
        teamLayoutByTeam[teamId] = { order: [], hidden: ids, maximized: null };
      }
    }
  } catch {
    // Ignore malformed legacy layout.
  }
  let teamAgentRowSeq = 0;
  let availableSkills = [];
  let sessionSkills = [];
  let skillsLoaded = false;
  let appSettings = {
    defaults: {
      provider: '',
      model: '',
      cwd: '/workspace',
      network_policy: 'allowlist',
      network_allow: [],
    },
  };
  let templates = [];
  let pendingAttachments = [];
  let teamDragId = null;
  const skillPickerStates = new WeakMap();
  const boundSkillPickers = new WeakSet();
  const ALLOWED_IMAGE_MIMES = new Set(['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'image/bmp', 'image/avif']);
  const MAX_PENDING_IMAGES = 8;
  const MAX_IMAGE_FILE_BYTES = 10 * 1024 * 1024;
  const MAX_TEAM_MEMBERS = 16;
  const DEFAULT_MEMBER_PROMPT = 'You are a team member. Work on the tasks assigned by the master, report concrete results and blockers using team_message, and ask when unsure.';
  let archivedExpanded = localStorage.getItem('herdr-chat-archived-open') === '1';
  let contextMenuWorkspaceId = null;
  let usageWorkspaceId = null;
  let usageData = null;

  // ---------- Utilities ----------
  function escapeHtml(value) {
    return String(value ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function resolveImageSrc(rawSrc, chatId) {
    const src = String(rawSrc || '').trim();
    if (!src) return '';
    if (/^(https?:\/\/|data:image\/|\/api\/)/i.test(src)) return src;
    if (!chatId) return '';
    if (src.startsWith('/workspace/')) {
      return `/api/chats/${encodeURIComponent(chatId)}/workspace-image?path=${encodeURIComponent(src)}`;
    }
    if (!src.startsWith('/') && /\.(png|jpe?g|gif|webp|bmp|avif)(?:[?#].*)?$/i.test(src)) {
      const rel = src.replace(/^\.\//, '').replace(/^workspace\//, '');
      const full = `/workspace/${rel}`;
      return `/api/chats/${encodeURIComponent(chatId)}/workspace-image?path=${encodeURIComponent(full)}`;
    }
    return '';
  }

  function renderImagesHtml(images) {
    if (!Array.isArray(images) || !images.length) return '';
    const chunks = [];
    for (const img of images) {
      if (!img) continue;
      let src = img.url || '';
      if (img.data) src = `data:${img.mime_type || 'image/png'};base64,${img.data}`;
      if (!src) continue;
      const alt = img.name || 'image';
      chunks.push(`<a class="msg-image-link" href="${escapeHtml(src)}" target="_blank" rel="noopener"><img class="msg-image" src="${escapeHtml(src)}" alt="${escapeHtml(alt)}" title="${escapeHtml(alt)}" loading="lazy"></a>`);
    }
    return chunks.length ? `<div class="msg-images">${chunks.join('')}</div>` : '';
  }

  function renderInline(raw, chatId) {
    const codeSpans = [];
    const images = [];
    let text = String(raw ?? '').replace(/`([^`\n]+)`/g, (_, code) => {
      codeSpans.push(code);
      return `\u0000CODE${codeSpans.length - 1}\u0000`;
    });
    text = text.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (m, alt, src) => {
      const resolved = resolveImageSrc(src, chatId);
      if (!resolved) return m;
      images.push({ alt, src: resolved });
      return `\u0000IMG${images.length - 1}\u0000`;
    });
    text = escapeHtml(text);
    text = text.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
    text = text.replace(/(^|\s)(https?:\/\/[^\s<]+)/g, (m, pre, url) => {
      const clean = url.replace(/[),.;]+$/, '');
      const trail = url.slice(clean.length);
      return `${pre}<a href="${clean}" target="_blank" rel="noopener noreferrer">${clean}</a>${trail}`;
    });
    text = text.replace(/\u0000CODE(\d+)\u0000/g, (_, i) => `<code>${escapeHtml(codeSpans[Number(i)])}</code>`);
    text = text.replace(/\u0000IMG(\d+)\u0000/g, (_, i) => {
      const img = images[Number(i)];
      return `<a class="msg-image-link" href="${escapeHtml(img.src)}" target="_blank" rel="noopener"><img class="md-image" src="${escapeHtml(img.src)}" alt="${escapeHtml(img.alt)}" loading="lazy"></a>`;
    });
    return text;
  }

  function renderMarkdown(raw, chatId) {
    const text = String(raw ?? '');
    if (!text) return '';
    const parts = text.split('```');
    let out = '';
    parts.forEach((part, idx) => {
      if (idx % 2 === 1) {
        let code = part;
        const newline = code.indexOf('\n');
        if (newline >= 0 && /^[a-zA-Z0-9_+-]*\s*$/.test(code.slice(0, newline))) {
          code = code.slice(newline + 1);
        }
        out += `<pre><code>${escapeHtml(code.replace(/\n$/, ''))}</code></pre>`;
      } else if (part.trim()) {
        const paragraphs = part.split(/\n{2,}/);
        out += paragraphs.map((p) => `<p>${renderInline(p.trim(), chatId).replace(/\n/g, '<br>')}</p>`).join('');
      }
    });
    return out;
  }

  async function api(path, options = {}) {
    const opts = { ...options, headers: { ...(options.headers || {}) } };
    const isFormData = typeof FormData !== 'undefined' && opts.body instanceof FormData;
    if (opts.body && typeof opts.body !== 'string' && !isFormData) {
      opts.headers['Content-Type'] = 'application/json';
      opts.body = JSON.stringify(opts.body);
    }
    let res;
    try {
      res = await fetch(path, opts);
    } catch (err) {
      throw Object.assign(new Error('Network error: cannot reach server'), { code: 'network_error' });
    }
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      const err = data.error || {};
      throw Object.assign(new Error(err.message || `Request failed (${res.status})`), {
        code: err.code || 'request_failed',
        status: res.status,
      });
    }
    return data;
  }

  function toast(message, type = '') {
    const div = document.createElement('div');
    div.className = `toast ${type}`;
    div.textContent = message;
    els.toasts.appendChild(div);
    setTimeout(() => {
      div.style.opacity = '0';
      div.style.transform = 'translateY(6px)';
      div.style.transition = 'all 0.18s';
      setTimeout(() => div.remove(), 200);
    }, 3400);
  }

  function formatTime(ms) {
    if (!ms) return '';
    const d = new Date(ms);
    if (Number.isNaN(d.getTime())) return '';
    const now = new Date();
    const sameDay = d.toDateString() === now.toDateString();
    if (sameDay) return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    const sameYear = d.getFullYear() === now.getFullYear();
    return d.toLocaleDateString([], sameYear ? { month: 'short', day: 'numeric' } : { year: 'numeric', month: 'short', day: 'numeric' });
  }

  function relativeTime(ms) {
    if (!ms) return '';
    const diff = Date.now() - ms;
    if (diff < 45000) return 'now';
    if (diff < 3600000) return `${Math.floor(diff / 60000)}m`;
    if (diff < 86400000) return `${Math.floor(diff / 3600000)}h`;
    return formatTime(ms);
  }

  function parseTimestamp(msg) {
    if (msg.timestamp_ms) return msg.timestamp_ms;
    if (msg.timestamp) {
      const t = new Date(msg.timestamp).getTime();
      if (!Number.isNaN(t)) return t;
    }
    return null;
  }

  function networkIcon(network) {
    const mode = network?.mode || 'allowlist';
    if (mode === 'none') return '🚫';
    if (mode === 'unrestricted') return '🌐';
    return '🛡';
  }

  function networkLabel(network) {
    const mode = network?.mode || 'allowlist';
    if (mode === 'none') return 'No internet';
    if (mode === 'unrestricted') return 'Unrestricted';
    const count = (network?.allow || []).length;
    return count ? `Allowlist · ${count}` : 'Allowlist';
  }

  function statusText(chat) {
    return chat.status_label || chat.status || 'unknown';
  }

  function initials(title) {
    const clean = String(title || 'π').trim();
    if (!clean) return 'π';
    const words = clean.split(/\s+/).filter(Boolean);
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return (words[0][0] + words[1][0]).toUpperCase();
  }

  function selectedChat() {
    return state.chats.find((c) => c.id === selectedId) || null;
  }

  // ---------- Connection / state ----------
  function connectEvents() {
    const source = new EventSource('/api/events');
    source.addEventListener('state', (event) => {
      try {
        applyState(JSON.parse(event.data));
      } catch (err) {
        console.error('bad state event', err);
      }
    });
    source.onopen = () => {
      // The initial state event arrives immediately after connection.
    };
    source.onerror = () => {
      setConnectionBadge(false, 'Reconnecting…');
    };
  }

  function setConnectionBadge(connected, overrideText) {
    const text = overrideText || (connected ? `Connected · Herdr ${state.herdr_version || ''}`.trim() : 'Offline');
    const dotClass = connected ? 'green' : 'red';
    els.connStatus.innerHTML = `<span class="dot ${dotClass}"></span> ${escapeHtml(text)}`;
    if (state.error && !connected) {
      els.errorBanner.textContent = state.error;
      els.errorBanner.classList.remove('hidden');
    } else {
      els.errorBanner.classList.add('hidden');
    }
  }

  function applyState(next) {
    const prevSelected = selectedChat();
    state = next || state;
    if (!selectedId || !selectedChat()) {
      const stored = state.chats.find((c) => c.id === selectedId);
      if (!stored) {
        selectedId = state.chats.length ? state.chats[0].id : null;
      }
    }
    const selectionChanged = (prevSelected?.id || null) !== (selectedId || null);
    if (selectionChanged) {
      currentMessagesRevision = null;
      selectedMessages = [];
      blockedTerminalFetchedFor = null;
      els.messages.innerHTML = '';
    }
    setConnectionBadge(Boolean(state.connected), state.connected ? null : (state.error ? 'Herdr offline' : 'Reconnecting…'));
    els.backendLabel.textContent = state.network_backend || 'egress-proxy';
    els.chatCount.textContent = `${state.chats.length} chat${state.chats.length === 1 ? '' : 's'}`;
    renderSidebar();
    renderMain();
    const chat = selectedChat();
    if (chat && isTeamView(chat)) {
      refreshTeamMessages(chat);
    } else if (chat && chat.message_revision !== currentMessagesRevision) {
      loadMessages(chat.id, { preserveScroll: prevSelected && prevSelected.id === chat.id });
    }
    if (chat) {
      updateLiveForSelection();
    } else {
      stopTerminalPolling();
    }
  }

  async function fetchState() {
    try {
      const data = await api('/api/state');
      applyState(data);
    } catch (err) {
      setConnectionBadge(false, 'Offline');
    }
  }

  async function fetchModels() {
    try {
      modelsInfo = await api('/api/models');
      populateModelInputs();
    } catch (err) {
      // Non-fatal; defaults still work.
    }
  }

  async function fetchSkills(force = false) {
    if (skillsLoaded && !force) return availableSkills;
    try {
      const data = await api('/api/skills');
      availableSkills = data.skills || [];
      skillsLoaded = true;
    } catch (err) {
      // Non-fatal; the picker shows an empty state.
    }
    return availableSkills;
  }

  async function fetchSettings() {
    try {
      const data = await api('/api/settings');
      if (data && data.defaults) appSettings = data;
    } catch (err) {
      // Keep local defaults if the request fails.
    }
    return appSettings;
  }

  async function fetchTemplates() {
    try {
      const data = await api('/api/templates');
      templates = Array.isArray(data.templates) ? data.templates : [];
    } catch (err) {
      // Non-fatal; template pickers simply stay empty.
    }
    return templates;
  }

  function settingsDefaults() {
    const d = appSettings?.defaults || {};
    return {
      provider: d.provider || modelsInfo.default_provider || '',
      model: d.model || modelsInfo.default_model || '',
      cwd: d.cwd || '/workspace',
      network_policy: d.network_policy || 'allowlist',
      network_allow: Array.isArray(d.network_allow) ? d.network_allow : [],
    };
  }

  // ---------- Skills picker ----------
  function skillLabel(id) {
    const value = String(id || '');
    const idx = value.lastIndexOf('/');
    return idx >= 0 ? value.slice(idx + 1) : value;
  }

  function pickerSkills() {
    const seen = new Set();
    const merged = [];
    for (const skill of [...availableSkills, ...sessionSkills]) {
      if (!skill || !skill.id || seen.has(skill.id)) continue;
      seen.add(skill.id);
      merged.push(skill);
    }
    return merged;
  }

  function fuzzyScore(query, haystack) {
    const q = String(query || '').toLowerCase().trim();
    if (!q) return 1;
    const h = String(haystack || '').toLowerCase();
    if (!h) return -1;
    let qi = 0;
    let score = 0;
    let streak = 0;
    for (let i = 0; i < h.length && qi < q.length; i += 1) {
      if (h[i] === q[qi]) {
        score += 1 + streak * 2;
        if (i === 0 || /[\s/_-]/.test(h[i - 1])) score += 3;
        streak += 1;
        qi += 1;
      } else {
        streak = 0;
      }
    }
    if (qi < q.length) return -1;
    const substring = h.indexOf(q);
    if (substring >= 0) score += Math.max(0, 40 - substring * 0.4);
    if (h.startsWith(q)) score += 25;
    return score;
  }

  function skillFolderInfo(skill) {
    const id = String(skill.id || '');
    if (skill.saved === false) {
      return { key: '__session__', label: 'Session uploads', priority: 1 };
    }
    const parts = id.split('/').filter(Boolean);
    if (parts.length > 1) {
      const label = parts.slice(0, -1).join('/');
      return { key: `library:${label}`, label, priority: 2 };
    }
    return { key: '__library__', label: 'Skill library', priority: 0 };
  }

  function pickerStateFor(el) {
    let st = skillPickerStates.get(el);
    if (!st) {
      st = { query: '', collapsed: new Set(), selected: new Set() };
      skillPickerStates.set(el, st);
    }
    if (!(st.selected instanceof Set)) st.selected = new Set(Array.isArray(st.selected) ? st.selected : []);
    return st;
  }

  function renderSkillsPicker(el, opts = {}) {
    const st = pickerStateFor(el);
    const allSelected = opts.allSelected === true;
    const skills = pickerSkills();
    const validIds = new Set(skills.map((s) => s.id));
    for (const id of [...st.selected]) {
      if (!validIds.has(id)) st.selected.delete(id);
    }
    if (Array.isArray(opts.selectedIds)) {
      st.selected = new Set(opts.selectedIds.filter((id) => validIds.has(id)));
    } else if (allSelected) {
      st.selected = new Set(skills.map((s) => s.id));
    }
    const selected = st.selected;
    if (!skills.length) {
      el.innerHTML = `<span class="skill-empty">No skills found. Upload an archive or add a folder containing SKILL.md to ./skills on the host${skillsLoaded ? '' : ' (loading…)'}.</span>`;
      return;
    }
    const query = st.query.trim();
    const scored = skills
      .map((skill) => {
        const haystack = `${skill.name || ''} ${skill.id || ''} ${skill.description || ''}`;
        return { skill, score: query ? fuzzyScore(query, haystack) : 1 };
      })
      .filter((entry) => entry.score >= 0);
    scored.sort((a, b) => {
      if (query) return b.score - a.score || String(a.skill.name || a.skill.id).localeCompare(String(b.skill.name || b.skill.id));
      return String(a.skill.name || a.skill.id).localeCompare(String(b.skill.name || b.skill.id));
    });
    const groupsByKey = new Map();
    for (const entry of scored) {
      const info = skillFolderInfo(entry.skill);
      if (!groupsByKey.has(info.key)) {
        groupsByKey.set(info.key, { key: info.key, label: info.label, priority: info.priority, skills: [] });
      }
      groupsByKey.get(info.key).skills.push(entry.skill);
    }
    const groups = [...groupsByKey.values()].sort((a, b) => a.priority - b.priority || a.label.localeCompare(b.label));
    const checkedCount = [...selected].filter((id) => skills.some((s) => s.id === id)).length;
    const folderHtml = groups.map((group) => {
      const collapsed = !query && st.collapsed.has(group.key);
      const rows = group.skills.map((skill) => {
        const desc = skill.description || '';
        const sessionOnly = skill.saved === false;
        const checked = selected.has(skill.id);
        const leaf = skillLabel(skill.id);
        return `<label class="skill-option" title="${escapeHtml(desc)}">
          <input type="checkbox" value="${escapeHtml(skill.id)}" ${checked ? 'checked' : ''}>
          <span class="skill-option-icon">📄</span>
          <span class="skill-option-text">
            <strong>${escapeHtml(skill.name || leaf)}${sessionOnly ? '<span class="skill-option-tag">session only</span>' : ''} <span class="muted">· ${escapeHtml(skill.id)}</span></strong>
            <small>${escapeHtml(desc)}</small>
          </span>
        </label>`;
      }).join('');
      return `<div class="skill-folder ${collapsed ? 'collapsed' : ''}" data-skill-group="${escapeHtml(group.key)}">
        <button type="button" class="skill-folder-head" data-skill-folder="${escapeHtml(group.key)}" title="Toggle folder">
          <span class="chev">▾</span>
          <span class="skill-folder-icon">📁</span>
          <span class="skill-folder-label">${escapeHtml(group.label)}</span>
          <span class="muted skill-folder-count">${group.skills.length}</span>
        </button>
        <div class="skill-folder-body">${rows}</div>
      </div>`;
    }).join('');
    el.innerHTML = `
      <div class="skills-picker-head">
        <span class="muted">${scored.length} of ${skills.length} skill${skills.length === 1 ? '' : 's'} · <span data-skills-checked>${checkedCount} selected</span></span>
        <span class="skills-picker-actions">
          <button type="button" class="btn ghost small" data-skills-all title="Select all skills currently shown">All shown</button>
          <button type="button" class="btn ghost small" data-skills-none title="Clear all selections">Clear</button>
        </span>
      </div>
      <div class="skills-search-wrap">
        <span class="skills-search-icon">⌕</span>
        <input type="search" class="skills-search-input" data-skills-search placeholder="Fuzzy search skills… (e.g. revw, dbg)" value="${escapeHtml(st.query)}" autocomplete="off">
        ${st.query ? '<button type="button" class="skills-search-clear" data-skills-search-clear title="Clear search">×</button>' : ''}
      </div>
      ${scored.length ? `<div class="skills-tree">${folderHtml}</div>` : `<div class="skill-empty">No skills match “${escapeHtml(st.query)}”.</div>`}`;
    if (opts.focusSearch) {
      const input = el.querySelector('[data-skills-search]');
      if (input) {
        input.focus();
        input.setSelectionRange(input.value.length, input.value.length);
      }
    }
  }

  async function uploadSkillArchive(prefix) {
    const isChat = prefix === 'nc';
    const fileInput = isChat ? els.ncSkillUpload : els.ntSkillUpload;
    const saveInput = isChat ? els.ncSkillSave : els.ntSkillSave;
    const statusEl = isChat ? els.ncSkillUploadStatus : els.ntSkillUploadStatus;
    const picker = isChat ? els.ncSkills : els.ntSkills;
    const file = fileInput?.files && fileInput.files[0];
    if (!file) {
      toast('Choose a .zip, .tar, or .tar.gz skill archive first', 'error');
      return;
    }
    const save = Boolean(saveInput?.checked);
    const currentSelected = selectedSkillIds(picker);
    const form = new FormData();
    form.append('file', file, file.name);
    if (statusEl) statusEl.textContent = save ? 'Uploading and saving to library…' : 'Uploading for this session only…';
    try {
      const result = await api(`/api/skills/upload?save=${save ? 'true' : 'false'}`, {
        method: 'POST',
        body: form,
      });
      const uploaded = result.skills || [];
      if (!uploaded.length) throw new Error('No skills were found in the uploaded archive');
      if (save) {
        await fetchSkills(true);
        for (const skill of uploaded) {
          skill.saved = true;
          if (!availableSkills.some((s) => s.id === skill.id)) availableSkills.push(skill);
        }
      } else {
        for (const skill of uploaded) {
          skill.saved = false;
          if (!sessionSkills.some((s) => s.id === skill.id)) sessionSkills.push(skill);
        }
      }
      const newIds = uploaded.map((s) => s.id);
      renderSkillsPicker(picker, { selectedIds: [...new Set([...currentSelected, ...newIds])] });
      const names = uploaded.map((s) => s.name || skillLabel(s.id)).join(', ');
      const message = `${uploaded.length} skill${uploaded.length === 1 ? '' : 's'} ${save ? 'saved to library' : 'loaded for this session'}: ${names}`;
      if (statusEl) statusEl.textContent = message;
      toast(message, 'success');
    } catch (err) {
      if (statusEl) statusEl.textContent = '';
      toast(err.message || 'Skill upload failed', 'error');
    } finally {
      fileInput.value = '';
    }
  }

  function selectedSkillIds(el) {
    const st = skillPickerStates.get(el);
    if (st && st.selected instanceof Set) return [...st.selected];
    return [...el.querySelectorAll('input[type="checkbox"]:checked')].map((cb) => cb.value);
  }

  function updateSkillPickerCount(el) {
    const st = pickerStateFor(el);
    const countEl = el.querySelector('[data-skills-checked]');
    if (!countEl) return;
    const ids = new Set(pickerSkills().map((s) => s.id));
    const count = [...st.selected].filter((id) => ids.has(id)).length;
    countEl.textContent = `${count} selected`;
  }

  function applySkillSelectionToPicker(el, ids) {
    const wanted = Array.isArray(ids) ? ids.map(String) : [];
    const available = new Set(pickerSkills().map((s) => s.id));
    const valid = wanted.filter((id) => available.has(id));
    const missing = wanted.filter((id) => !available.has(id));
    renderSkillsPicker(el, { selectedIds: valid });
    if (missing.length) {
      toast(`${missing.length} template skill${missing.length === 1 ? '' : 's'} not available: ${missing.join(', ')}`, 'error');
    }
  }

  function bindSkillPicker(el) {
    if (boundSkillPickers.has(el)) return;
    boundSkillPickers.add(el);
    el.addEventListener('input', (event) => {
      const input = event.target.closest('[data-skills-search]');
      if (!input) return;
      const st = pickerStateFor(el);
      st.query = input.value;
      renderSkillsPicker(el, { preserveSelection: true, focusSearch: true });
    });
    el.addEventListener('change', (event) => {
      const cb = event.target.closest('input[type="checkbox"]');
      if (!cb) return;
      const st = pickerStateFor(el);
      if (cb.checked) st.selected.add(cb.value);
      else st.selected.delete(cb.value);
      updateSkillPickerCount(el);
    });
    el.addEventListener('click', (event) => {
      const st = pickerStateFor(el);
      if (event.target.closest('[data-skills-all]')) {
        el.querySelectorAll('input[type="checkbox"]').forEach((cb) => {
          cb.checked = true;
          st.selected.add(cb.value);
        });
        renderSkillsPicker(el, { preserveSelection: true });
      } else if (event.target.closest('[data-skills-none]')) {
        st.selected.clear();
        el.querySelectorAll('input[type="checkbox"]').forEach((cb) => { cb.checked = false; });
        renderSkillsPicker(el, { preserveSelection: true });
      } else if (event.target.closest('[data-skills-search-clear]')) {
        st.query = '';
        renderSkillsPicker(el, { preserveSelection: true, focusSearch: true });
      } else {
        const folderBtn = event.target.closest('[data-skill-folder]');
        if (folderBtn) {
          const key = folderBtn.getAttribute('data-skill-folder');
          if (st.collapsed.has(key)) st.collapsed.delete(key);
          else st.collapsed.add(key);
          renderSkillsPicker(el, { preserveSelection: true });
        }
      }
    });
  }

  // ---------- Sidebar ----------
  function workspaceById(id) {
    return (state.workspaces || []).find((w) => w.id === id) || null;
  }

  function groupChats() {
    const q = searchQuery.trim().toLowerCase();
    const filtered = state.chats.filter((chat) => {
      if (!q) return true;
      return [
        chat.title,
        chat.agent_name,
        chat.workspace_label,
        chat.team_name,
        chat.cwd,
        chat.preview,
        chat.model,
        chat.tab_label,
        ...(chat.skills || []),
        ...(chat.skills || []).map(skillLabel),
      ]
        .filter(Boolean)
        .some((v) => String(v).toLowerCase().includes(q));
    });
    const groups = [];
    const byWs = new Map();
    const wsById = new Map((state.workspaces || []).map((w) => [w.id, w]));
    for (const chat of filtered) {
      let group = byWs.get(chat.workspace_id);
      if (!group) {
        const ws = wsById.get(chat.workspace_id);
        group = {
          id: chat.workspace_id,
          label: chat.workspace_label || ws?.label || 'Workspace',
          chats: [],
          order: chat.workspace_number ?? ws?.number ?? 9999,
          archived: Boolean(ws?.archived),
        };
        byWs.set(chat.workspace_id, group);
        groups.push(group);
      } else if (!group.archived) {
        const ws = wsById.get(chat.workspace_id);
        if (ws?.archived) group.archived = true;
      }
      group.chats.push(chat);
    }
    groups.sort((a, b) => a.order - b.order);
    return groups;
  }

  function workspaceGroupHtml(group) {
    const collapsed = collapsedWorkspaces.has(group.id);
    const archived = Boolean(group.archived);
    const chunks = [];
    chunks.push(`<div class="workspace-group ${collapsed ? 'collapsed' : ''} ${archived ? 'archived' : ''}" data-ws="${escapeHtml(group.id)}">`);
    chunks.push(`<div class="workspace-head" data-ws-toggle="${escapeHtml(group.id)}" title="Right-click for workspace actions">
      <span class="chev">▾</span>
      <span class="ws-label">${archived ? '📦 ' : ''}${escapeHtml(group.label)}</span>
      <span class="ws-count">${group.chats.length}</span>
      <button type="button" class="ws-menu-btn" data-ws-menu="${escapeHtml(group.id)}" title="Workspace actions" aria-label="Workspace actions">⋯</button>
    </div>`);
    chunks.push('<div class="workspace-chats">');
    for (const chat of group.chats) {
      const active = chat.id === selectedId ? 'active' : '';
      const lastMs = chat.last_activity_ms || chat.created_at;
      const preview = chat.preview || (chat.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet');
      let badge = '';
      if (chat.status === 'blocked') badge = '<span class="badge blocked">!</span>';
      else if (chat.status === 'done') badge = '<span class="badge done">✓</span>';
      else if (chat.status === 'working' || chat.status === 'starting') badge = '<span class="spinner small"></span>';
      else if (chat.status === 'idle') badge = '<span class="badge">π</span>';
      chunks.push(`<div class="chat-row ${active}" data-chat-id="${escapeHtml(chat.id)}" role="listitem" tabindex="0">
        <div class="avatar">${escapeHtml(initials(chat.title))}
          <span class="status-dot ${escapeHtml(chat.status || 'unknown')}"></span>
        </div>
        <div class="chat-row-main">
          <div class="chat-row-top">
            <span class="chat-row-title">${escapeHtml(chat.title)}</span>
            <span class="chat-row-time">${escapeHtml(relativeTime(lastMs))}</span>
          </div>
          <div class="chat-row-bottom">
            <span class="chat-row-preview ${chat.status === 'done' ? 'unread' : ''}">${escapeHtml(preview)}</span>
            ${badge}
            ${chat.team_id ? `<span class="team-tag" title="${chat.team_role === 'master' ? 'Team master' : 'Team member'} · ${escapeHtml(chat.team_name || 'Team')}">${chat.team_role === 'master' ? '👑' : '👥'}</span>` : ''}
            <span class="net-tag" title="${escapeHtml(networkLabel(chat.network))}">${networkIcon(chat.network)}</span>
          </div>
        </div>
      </div>`);
    }
    chunks.push('</div></div>');
    return chunks.join('');
  }

  function renderSidebar() {
    const groups = groupChats();
    if (!groups.length) {
      els.chatList.innerHTML = `<div class="list-empty">${state.chats.length ? 'No chats match your search.' : 'No agent chats yet. Start one with ＋.'}</div>`;
      return;
    }
    const activeGroups = groups.filter((g) => !g.archived);
    const archivedGroups = groups.filter((g) => g.archived);
    const chunks = [];
    for (const group of activeGroups) {
      chunks.push(workspaceGroupHtml(group));
    }
    if (archivedGroups.length) {
      chunks.push(`<button type="button" class="archived-toggle" data-archived-toggle aria-expanded="${archivedExpanded ? 'true' : 'false'}">
        <span class="chev">${archivedExpanded ? '▾' : '▸'}</span>
        <span>📦 Archived workspaces</span>
        <span class="count">${archivedGroups.length}</span>
      </button>`);
      if (archivedExpanded) {
        for (const group of archivedGroups) {
          chunks.push(workspaceGroupHtml(group));
        }
      }
    }
    els.chatList.innerHTML = chunks.join('');
  }

  function selectChat(id, opts = {}) {
    if (!id) return;
    const target = state.chats.find((c) => c.id === id);
    if (target?.team_id && isTeamPaneHidden(target.team_id, id)) {
      setTeamPaneHidden(target.team_id, id, false);
    }
    const changed = selectedId !== id;
    selectedId = id;
    localStorage.setItem('herdr-chat-selected', id);
    if (changed) {
      currentMessagesRevision = null;
      selectedMessages = [];
      blockedTerminalFetchedFor = null;
      els.messages.innerHTML = '';
      stopTerminalPolling();
    }
    document.body.classList.remove('sidebar-open');
    renderSidebar();
    renderMain();
    const chat = selectedChat();
    if (chat) {
      if (isTeamView(chat)) {
        renderTeamView(chat);
        refreshTeamMessages(chat);
      } else {
        loadMessages(chat.id);
      }
      updateLiveForSelection();
    }
    if (opts.focusInput) {
      setTimeout(() => els.messageInput.focus(), 0);
    }
  }

  // ---------- Main chat view ----------
  function renderMain() {
    const chat = selectedChat();
    if (!chat) {
      els.emptyState.classList.remove('hidden');
      els.chatView.classList.add('hidden');
      stopTerminalPolling();
      return;
    }
    els.emptyState.classList.add('hidden');
    els.chatView.classList.remove('hidden');

    els.chatTitle.textContent = chat.title;
    els.chatAvatar.textContent = initials(chat.title);
    els.statusPill.className = `status-pill ${chat.status}`;
    els.statusPill.textContent = statusText(chat);
    const metaParts = [
      chat.team_name ? `👥 Team: ${chat.team_name}${chat.team_role === 'master' ? ' (you are viewing the master)' : ''}` : null,
      chat.workspace_label,
      chat.cwd,
      chat.model,
      chat.skills?.length ? `🧩 ${chat.skills.map(skillLabel).join(', ')}` : null,
      chat.skills?.length ? `🔧 Skill tools ${chat.allow_skill_tools ? 'allowed' : 'blocked'}` : null,
    ].filter(Boolean);
    els.chatMeta.textContent = metaParts.join(' · ');
    els.chatMeta.title = metaParts.join(' · ');
    const inTeam = isTeamView(chat);
    els.teamView.classList.toggle('hidden', !inTeam);
    els.messages.classList.toggle('hidden', inTeam);
    if (inTeam) {
      renderTeamView(chat);
    }

    const netBtn = $('networkBtn');
    netBtn.textContent = `${networkIcon(chat.network)} Network`;
    netBtn.title = `Internet access: ${networkLabel(chat.network)} (click to configure)`;

    if (chat.status === 'blocked') {
      els.chatBanner.textContent = 'This agent is waiting for input. Use the quick keys below or open the terminal to see the prompt.';
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.remove('hidden');
    } else if (!state.connected) {
      els.chatBanner.textContent = state.error || 'Herdr is not connected.';
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.add('hidden');
    } else {
      els.chatBanner.classList.add('hidden');
      els.keyBar.classList.add('hidden');
    }

    const isWorking = chat.status === 'working' || chat.status === 'starting';
    els.pauseBtn.classList.toggle('hidden', !isWorking);
    els.cancelBtn.classList.toggle('hidden', !isWorking);
    els.messageInput.placeholder = chat.status === 'blocked'
      ? 'Type a reply or use the keys above…'
      : isWorking
        ? 'Queue guidance while the agent is working…'
        : 'Write a message…';
    els.composerHint.textContent = isWorking
      ? 'Agent is working · messages are queued/steer · Enter to send'
      : 'Enter to send · Shift+Enter for a new line';
    els.sendBtn.disabled = !state.connected;
    els.sendBtn.title = isWorking ? 'Queue / steer message (Enter)' : 'Send (Enter)';
  }

  function buildMessagesHtml(chat, messages, opts = {}) {
    const compact = Boolean(opts.compact);
    if (!messages.length) {
      if (compact) return '';
      const quick = [
        'Inspect the workspace and summarize what is here.',
        'Introduce yourself and list the tools you have.',
        'Check git status and report anything unexpected.',
      ];
      return `<div class="empty-chat">
        <h3>${escapeHtml(chat.title)}</h3>
        <p>${chat.status === 'starting' ? 'The Pi agent is starting inside its Herdr pane…' : 'No messages yet. Send a prompt to start the conversation.'}</p>
        <div class="quick-prompts">
          ${quick.map((p) => `<button class="quick-prompt" data-quick="${escapeHtml(p)}">${escapeHtml(p)}</button>`).join('')}
        </div>
      </div>`;
    }
    const chunks = [];
    let lastDay = '';
    for (const msg of messages) {
      const ms = parseTimestamp(msg);
      if (!compact) {
        const day = ms ? new Date(ms).toDateString() : '';
        if (day && day !== lastDay) {
          lastDay = day;
          chunks.push(`<div class="day-divider">${escapeHtml(new Date(ms).toLocaleDateString([], { weekday: 'short', month: 'short', day: 'numeric' }))}</div>`);
        }
      }
      const time = ms ? formatTime(ms) : '';
      if (msg.role === 'user') {
        chunks.push(`<div class="msg user" data-msg-id="${escapeHtml(msg.id)}">
          <div class="bubble">${renderMarkdown(msg.text, chat.id)}${renderImagesHtml(msg.images)}</div>
          <div class="msg-meta">${escapeHtml(time)} <span class="ticks">✓</span></div>
        </div>`);
      } else if (msg.role === 'assistant') {
        const parts = [];
        if (msg.thinking) {
          parts.push(`<details class="thinking"><summary>Thinking</summary><div class="thinking-body">${escapeHtml(msg.thinking)}</div></details>`);
        }
        if (msg.tool_calls?.length) {
          for (const tc of msg.tool_calls) {
            parts.push(`<details class="toolcall"><summary><span class="tool-name">⚙ ${escapeHtml(tc.name || 'tool')}</span> <span class="muted">· ${escapeHtml((tc.id || '').slice(0, 18))}</span></summary><pre class="tool-args">${escapeHtml(tc.arguments || '')}</pre></details>`);
          }
        }
        if (msg.images?.length) {
          parts.push(renderImagesHtml(msg.images));
        }
        if (msg.text) {
          parts.push(`<div class="msg-text">${renderMarkdown(msg.text, chat.id)}</div>`);
        }
        if (msg.error_message) {
          parts.push(`<div class="msg-aborted"><strong>${msg.stop_reason === 'aborted' ? 'Interrupted' : 'Model error'}:</strong> ${escapeHtml(msg.error_message)}</div>`);
        }
        if (!parts.length) {
          parts.push(`<div class="msg-text"><p class="muted">${msg.stop_reason === 'aborted' ? 'Run cancelled.' : 'No text content.'}</p></div>`);
        }
        const aborted = msg.stop_reason === 'aborted' || msg.stop_reason === 'error';
        if (aborted) {
          const label = msg.stop_reason === 'aborted'
            ? 'Cancelled / interrupted'
            : (msg.error_message ? 'Request failed · see error above' : `Stopped: ${escapeHtml(msg.stop_reason)}`);
          parts.push(`<div class="msg-aborted">${label}</div>`);
        }
        const metaBits = [];
        if (msg.model) metaBits.push(`<span class="model">${escapeHtml(msg.model)}</span>`);
        if (msg.usage) metaBits.push(`<span>${escapeHtml(msg.usage)}</span>`);
        if (time) metaBits.push(`<span>${escapeHtml(time)}</span>`);
        chunks.push(`<div class="msg assistant" data-msg-id="${escapeHtml(msg.id)}">
          <div class="bubble ${aborted ? 'stopped' : ''}">${parts.join('')}</div>
          <div class="msg-meta">${metaBits.join(' · ')}</div>
        </div>`);
      } else if (msg.role === 'tool') {
        const errClass = msg.is_error ? 'error' : '';
        const title = `🔧 ${msg.tool_name || 'tool'} ${msg.is_error ? '· error' : ''}`;
        const preview = String(msg.text || '').split('\n')[0].slice(0, 100) || (msg.images?.length ? '[image]' : '');
        const imagesHtml = renderImagesHtml(msg.images);
        chunks.push(`<div class="msg tool" data-msg-id="${escapeHtml(msg.id)}">
          <details class="tool-result ${errClass}" ${msg.is_error || imagesHtml ? 'open' : ''}>
            <summary>${escapeHtml(title)} <span class="muted">· ${escapeHtml(preview)}${String(msg.text || '').length > preview.length ? '…' : ''}</span></summary>
            <pre>${escapeHtml(msg.text || '')}</pre>
            ${imagesHtml}
          </details>
        </div>`);
      } else if (msg.role === 'system') {
        chunks.push(`<div class="msg system" data-msg-id="${escapeHtml(msg.id)}"><div class="bubble">${escapeHtml(msg.text)}</div></div>`);
      }
    }
    return chunks.join('');
  }

  function renderMessages() {
    const chat = selectedChat();
    if (!chat) return;
    els.messages.innerHTML = buildMessagesHtml(chat, selectedMessages, { compact: false });
  }

  // ---------- Team panes ----------
  function teamMembersFor(chat) {
    if (!chat?.team_id) return chat ? [chat] : [];
    return state.chats
      .filter((c) => c.team_id === chat.team_id)
      .sort((a, b) => {
        const am = a.team_role === 'master' ? 0 : 1;
        const bm = b.team_role === 'master' ? 0 : 1;
        return am - bm || String(a.title || '').localeCompare(String(b.title || ''));
      });
  }

  function teamLayout(teamId, members) {
    const memberIds = members.map((m) => m.id);
    const existing = teamLayoutByTeam[teamId] && typeof teamLayoutByTeam[teamId] === 'object'
      ? teamLayoutByTeam[teamId]
      : {};
    const order = Array.isArray(existing.order)
      ? existing.order.filter((id) => memberIds.includes(id))
      : [];
    for (const member of members) {
      if (!order.includes(member.id)) order.push(member.id);
    }
    const hidden = Array.isArray(existing.hidden)
      ? existing.hidden.filter((id) => memberIds.includes(id))
      : [];
    const maximized = existing.maximized && memberIds.includes(existing.maximized)
      ? existing.maximized
      : null;
    const layout = { order, hidden, maximized };
    teamLayoutByTeam[teamId] = layout;
    return layout;
  }

  function saveTeamLayout(teamId, layout) {
    teamLayoutByTeam[teamId] = layout;
    localStorage.setItem('herdr-chat-team-layout', JSON.stringify(teamLayoutByTeam));
  }

  function orderedTeamMembers(chat) {
    const base = teamMembersFor(chat);
    if (!chat?.team_id) return base;
    const layout = teamLayout(chat.team_id, base);
    const byId = new Map(base.map((m) => [m.id, m]));
    return layout.order.map((id) => byId.get(id)).filter(Boolean);
  }

  function isTeamView(chat) {
    return Boolean(chat?.team_id && teamMembersFor(chat).length > 1);
  }

  function isTeamPaneHidden(teamId, chatId) {
    const layout = teamLayoutByTeam[teamId];
    return Boolean(layout && Array.isArray(layout.hidden) && layout.hidden.includes(chatId));
  }

  function setTeamPaneHidden(teamId, chatId, hidden) {
    const members = state.chats.filter((c) => c.team_id === teamId);
    const layout = teamLayout(teamId, members);
    const hiddenSet = new Set(layout.hidden);
    if (hidden) hiddenSet.add(chatId);
    else hiddenSet.delete(chatId);
    layout.hidden = [...hiddenSet];
    if (hidden && layout.maximized === chatId) layout.maximized = null;
    if (!hidden && layout.maximized === null && layout.hidden.length === 0) {
      // Keep existing maximized state untouched; this branch only normalizes empty hidden.
    }
    saveTeamLayout(teamId, layout);
  }

  function renderTeamView(chat) {
    if (!isTeamView(chat)) {
      els.teamBar.innerHTML = '';
      els.teamPanes.innerHTML = '';
      els.teamPanes.classList.remove('maximized');
      return;
    }
    const members = orderedTeamMembers(chat);
    const layout = teamLayout(chat.team_id, members);
    const hidden = new Set(layout.hidden);
    const maximized = layout.maximized;
    const isMaximized = Boolean(maximized);
    els.teamPanes.classList.toggle('maximized', isMaximized);
    els.teamBar.innerHTML = `
      <div class="team-bar-label">👥 <strong>${escapeHtml(chat.team_name || 'Team')}</strong>
        <span class="muted">· click to select · double-click a pane to focus it · drag panes to reorder</span>
      </div>
      <div class="team-toggles">
        ${members.map((m) => {
          const isHidden = hidden.has(m.id);
          const isMaster = m.team_role === 'master';
          return `<button type="button" class="team-toggle ${isHidden ? 'off' : 'on'} ${m.id === chat.id ? 'active' : ''}" data-team-toggle="${escapeHtml(m.id)}" title="${isHidden ? 'Show' : 'Hide'} ${escapeHtml(m.title)} pane">
            <span class="dot ${escapeHtml(m.status || 'unknown')}"></span>
            ${isMaster ? '👑' : '👥'} ${escapeHtml(m.title)}
            <span class="team-toggle-eye">${isHidden ? 'show' : 'hide'}</span>
          </button>`;
        }).join('')}
        ${maximized ? '<button type="button" class="btn ghost small team-layout-btn" data-team-restore>↩ Restore layout</button>' : ''}
        ${hidden.size ? '<button type="button" class="btn ghost small team-layout-btn" data-team-show-all>Show all panes</button>' : ''}
      </div>`;
    const visible = maximized
      ? members.filter((m) => m.id === maximized)
      : members.filter((m) => !hidden.has(m.id));
    if (!visible.length) {
      els.teamPanes.innerHTML = '<div class="team-empty">All panes are hidden. Toggle a teammate above or click “Show all panes”.</div>';
      return;
    }
    els.teamPanes.innerHTML = visible.map((m) => {
      const isActive = m.id === chat.id;
      const isMaster = m.team_role === 'master';
      const isPaneMaximized = maximized === m.id;
      const messages = teamMessages.get(m.id) || [];
      const body = buildMessagesHtml(m, messages, { compact: true });
      const status = m.status_label || m.status || 'unknown';
      return `<section class="team-pane ${isActive ? 'active' : ''} ${isPaneMaximized ? 'maximized' : ''}" data-team-pane="${escapeHtml(m.id)}" draggable="${isMaximized ? 'false' : 'true'}">
        <header class="team-pane-head">
          <div class="team-pane-title">
            <span class="team-drag-handle" data-team-drag-handle title="${isMaximized ? 'Restore the layout to drag panes' : 'Drag to reorder panes'}">⋮⋮</span>
            <span class="avatar small">${escapeHtml(initials(m.title))}<span class="status-dot ${escapeHtml(m.status || 'unknown')}"></span></span>
            <span class="team-pane-name">${escapeHtml(m.title)}</span>
            <span class="role-badge ${isMaster ? 'master' : ''}">${isMaster ? 'MASTER' : 'member'}</span>
            ${m.skills?.length ? `<span class="skill-badge" title="Skills: ${escapeHtml(m.skills.join(', '))}">🧩 ${escapeHtml(m.skills.map(skillLabel).join(', '))}</span>` : ''}
            ${m.skills?.length ? `<span class="tool-policy-badge ${m.allow_skill_tools ? 'allowed' : ''}" title="Skill tool execution ${m.allow_skill_tools ? 'allowed' : 'blocked'} for this agent">🔧 ${m.allow_skill_tools ? 'tools allowed' : 'tools blocked'}</span>` : ''}
          </div>
          <div class="team-pane-meta">
            <span class="status-pill small ${escapeHtml(m.status || 'unknown')}">${escapeHtml(status)}</span>
            <span class="muted team-agent-name">${escapeHtml(m.agent_name || '')}</span>
            <button type="button" class="pane-btn" data-team-maximize="${escapeHtml(m.id)}" title="${isPaneMaximized ? 'Restore layout' : 'Focus this pane'}">${isPaneMaximized ? '⤡' : '⤢'}</button>
            <button type="button" class="pane-btn" data-team-hide="${escapeHtml(m.id)}" title="Hide this pane">×</button>
          </div>
        </header>
        <div class="team-pane-body">${body || `<div class="team-pane-empty">${m.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet.'}</div>`}</div>
        <footer class="team-pane-foot">${isActive ? 'Selected · composer below targets this agent' : 'Click to select this agent'}${isPaneMaximized ? ' · double-click to restore layout' : ''}</footer>
      </section>`;
    }).join('');
    requestAnimationFrame(() => {
      els.teamPanes.querySelectorAll('.team-pane-body').forEach((el) => {
        el.scrollTop = el.scrollHeight;
      });
    });
  }

  function refreshTeamMessages(teamChat) {
    if (!teamChat?.team_id) return;
    for (const member of teamMembersFor(teamChat)) {
      if (teamLoading.has(member.id)) continue;
      if (teamRevisions.get(member.id) === member.message_revision) continue;
      teamLoading.add(member.id);
      const expectedRevision = member.message_revision;
      api(`/api/chats/${encodeURIComponent(member.id)}/messages`)
        .then((data) => {
          teamMessages.set(member.id, data.messages || []);
          teamRevisions.set(member.id, expectedRevision);
        })
        .catch(() => {})
        .finally(() => {
          teamLoading.delete(member.id);
          const current = selectedChat();
          if (current && current.team_id === teamChat.team_id) {
            renderTeamView(current);
          }
        });
    }
  }

  async function loadMessages(chatId, opts = {}) {
    const chat = state.chats.find((c) => c.id === chatId);
    if (!chat) return;
    const nearBottom = els.messages.scrollHeight - els.messages.scrollTop - els.messages.clientHeight < 180;
    try {
      const data = await api(`/api/chats/${encodeURIComponent(chatId)}/messages`);
      if (selectedId !== chatId) return;
      const prevRevision = currentMessagesRevision;
      if (data.chat_id !== selectedId) return;
      selectedMessages = data.messages || [];
      currentMessagesRevision = chat.message_revision;
      lastFetchedRevision[chatId] = chat.message_revision;
      renderMessages();
      if (!opts.preserveScroll || nearBottom || prevRevision === null) {
        requestAnimationFrame(() => {
          els.messages.scrollTop = els.messages.scrollHeight;
        });
      }
    } catch (err) {
      if (selectedId === chatId && err.status === 404) {
        // Chat disappeared; state refresh will clear the selection.
        return;
      }
      console.error('failed to load messages', err);
    }
  }

  async function refreshSelectedMessages(chatId) {
    const chat = state.chats.find((c) => c.id === chatId);
    if (!chat) return;
    await loadMessages(chatId, { preserveScroll: true });
  }

  // ---------- Live terminal / state polling ----------
  function stopTerminalPolling() {
    if (terminalTimer) {
      clearInterval(terminalTimer);
      terminalTimer = null;
    }
    els.livePanel.classList.add('hidden');
  }

  function updateLiveForSelection() {
    const chat = selectedChat();
    if (!chat || isTeamView(chat)) {
      stopTerminalPolling();
      return;
    }
    const shouldPoll = chat.status === 'working' || chat.status === 'starting' || chat.status === 'blocked';
    if (!shouldPoll) {
      stopTerminalPolling();
      return;
    }
    if (!terminalTimer) {
      fetchLiveTerminal();
      terminalTimer = setInterval(fetchLiveTerminal, 1200);
    }
  }

  async function fetchLiveTerminal() {
    const chat = selectedChat();
    if (!chat) return;
    if (chat.status !== 'working' && chat.status !== 'starting' && chat.status !== 'blocked') {
      stopTerminalPolling();
      return;
    }
    try {
      const data = await api(`/api/chats/${encodeURIComponent(chat.id)}/terminal?lines=45`);
      if (selectedId !== chat.id) return;
      els.livePanel.classList.remove('hidden');
      els.liveTitle.textContent = chat.status === 'blocked'
        ? 'Terminal · waiting for input'
        : chat.status === 'starting'
          ? 'Starting agent in terminal…'
          : 'Live terminal output';
      const text = (data.text || '').trimEnd();
      const wasNearBottom = els.liveText.scrollHeight - els.liveText.scrollTop - els.liveText.clientHeight < 50;
      els.liveText.textContent = text || '(no terminal output yet)';
      if (wasNearBottom) els.liveText.scrollTop = els.liveText.scrollHeight;
      if (chat.status === 'blocked' && blockedTerminalFetchedFor !== chat.id) {
        blockedTerminalFetchedFor = chat.id;
      }
    } catch (err) {
      // Terminal read can fail while pane is starting; keep quiet.
    }
  }

  // ---------- Image attachments ----------
  function readFileAsDataUrl(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result || ''));
      reader.onerror = () => reject(new Error(`Could not read ${file.name}`));
      reader.readAsDataURL(file);
    });
  }

  function renderAttachPreview() {
    if (!els.attachPreview) return;
    if (!pendingAttachments.length) {
      els.attachPreview.classList.add('hidden');
      els.attachPreview.innerHTML = '';
      return;
    }
    els.attachPreview.classList.remove('hidden');
    els.attachPreview.innerHTML = pendingAttachments.map((item) => `
      <div class="attach-item" title="${escapeHtml(item.name)}">
        <img src="${escapeHtml(item.dataUrl)}" alt="${escapeHtml(item.name)}">
        <span class="attach-name">${escapeHtml(item.name)}</span>
        <button type="button" class="attach-remove" data-remove-attachment="${escapeHtml(item.id)}" title="Remove image">×</button>
      </div>`).join('');
  }

  function clearPendingAttachments() {
    pendingAttachments = [];
    if (els.imageInput) els.imageInput.value = '';
    renderAttachPreview();
  }

  async function addImageFiles(fileList) {
    const files = [...(fileList || [])];
    if (!files.length) return;
    for (const file of files) {
      if (pendingAttachments.length >= MAX_PENDING_IMAGES) {
        toast(`At most ${MAX_PENDING_IMAGES} images can be attached to one message`, 'error');
        break;
      }
      let mime = String(file.type || '').toLowerCase();
      if (mime === 'image/jpg') mime = 'image/jpeg';
      if (!ALLOWED_IMAGE_MIMES.has(mime)) {
        toast(`Unsupported image type for ${file.name} (allowed: PNG, JPEG, GIF, WebP, BMP, AVIF)`, 'error');
        continue;
      }
      if (file.size > MAX_IMAGE_FILE_BYTES) {
        toast(`${file.name} is larger than ${Math.round(MAX_IMAGE_FILE_BYTES / (1024 * 1024))} MB`, 'error');
        continue;
      }
      try {
        const dataUrl = await readFileAsDataUrl(file);
        const comma = dataUrl.indexOf(',');
        if (comma < 0) throw new Error('invalid image data');
        pendingAttachments.push({
          id: `att-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
          name: file.name || 'image',
          mime,
          dataUrl,
          base64: dataUrl.slice(comma + 1),
        });
        renderAttachPreview();
      } catch (err) {
        toast(err.message || 'Could not read image', 'error');
      }
    }
    if (els.imageInput) els.imageInput.value = '';
  }

  // ---------- Sending / actions ----------
  async function sendMessage(text) {
    const chat = selectedChat();
    if (!chat) return;
    const body = String(text ?? '').trim();
    const attachments = pendingAttachments.slice();
    if (!body && !attachments.length) return;
    if (!state.connected) {
      toast('Herdr is not connected', 'error');
      return;
    }
    els.sendBtn.disabled = true;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}/messages`, {
        method: 'POST',
        body: {
          text: body,
          attachments: attachments.map((a) => ({
            filename: a.name,
            mime_type: a.mime,
            data_base64: a.base64,
          })),
        },
      });
      els.messageInput.value = '';
      clearPendingAttachments();
      autoGrowTextarea();
      setTimeout(() => refreshSelectedMessages(chat.id), 250);
      setTimeout(() => refreshSelectedMessages(chat.id), 900);
    } catch (err) {
      if (err.code === 'agent_blocked') {
        toast('Agent is blocked waiting for input — use the quick keys or terminal.', 'error');
      } else {
        toast(err.message, 'error');
      }
    } finally {
      els.sendBtn.disabled = !state.connected;
      els.messageInput.focus();
    }
  }

  async function pauseChat() {
    const chat = selectedChat();
    if (!chat) return;
    els.pauseBtn.disabled = true;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}/pause`, { method: 'POST' });
      toast('Interrupted current run (Esc)', 'success');
      setTimeout(fetchState, 300);
      setTimeout(() => refreshSelectedMessages(chat.id), 500);
    } catch (err) {
      toast(err.message, 'error');
    } finally {
      els.pauseBtn.disabled = false;
    }
  }

  async function cancelChat() {
    const chat = selectedChat();
    if (!chat) return;
    els.cancelBtn.disabled = true;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}/cancel`, { method: 'POST' });
      toast('Cancelled run and cleared the prompt queue', 'success');
      setTimeout(fetchState, 300);
      setTimeout(() => refreshSelectedMessages(chat.id), 700);
    } catch (err) {
      toast(err.message, 'error');
    } finally {
      els.cancelBtn.disabled = false;
    }
  }

  async function sendKeys(keys) {
    const chat = selectedChat();
    if (!chat) return;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}/keys`, {
        method: 'POST',
        body: { keys: Array.isArray(keys) ? keys : [keys] },
      });
      setTimeout(fetchState, 300);
      setTimeout(() => refreshSelectedMessages(chat.id), 700);
    } catch (err) {
      toast(err.message, 'error');
    }
  }

  async function deleteSelectedChat() {
    const chat = selectedChat();
    if (!chat) return;
    if (!confirm(`Close "${chat.title}" and stop its agent pane?`)) return;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}`, { method: 'DELETE' });
      toast('Chat closed', 'success');
      selectedId = null;
      currentMessagesRevision = null;
      selectedMessages = [];
      localStorage.removeItem('herdr-chat-selected');
      fetchState();
    } catch (err) {
      toast(err.message, 'error');
    }
  }

  function autoGrowTextarea() {
    const el = els.messageInput;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }

  // ---------- Workspace context menu ----------
  function formatCompactNumber(value) {
    const n = Number(value || 0);
    if (n >= 1e9) return `${(n / 1e9).toFixed(n >= 1e10 ? 0 : 1)}B`;
    if (n >= 1e6) return `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1)}M`;
    if (n >= 1e3) return `${(n / 1e3).toFixed(n >= 1e4 ? 0 : 1)}k`;
    return String(Math.round(n));
  }

  function formatNumber(value) {
    return Number(value || 0).toLocaleString();
  }

  function safeDownloadName(raw) {
    return String(raw || 'workspace').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 48) || 'workspace';
  }

  function downloadText(filename, content, mime = 'text/plain') {
    const blob = new Blob([content], { type: `${mime};charset=utf-8` });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1500);
  }

  function triggerWorkspaceDownload(workspaceId, format) {
    const ws = workspaceById(workspaceId);
    const a = document.createElement('a');
    a.href = `/api/workspaces/${encodeURIComponent(workspaceId)}/export?format=${encodeURIComponent(format)}`;
    a.download = `${safeDownloadName(ws?.label || workspaceId)}-${format === 'json' ? 'conversations.json' : 'conversations.md'}`;
    document.body.appendChild(a);
    a.click();
    a.remove();
  }

  function closeWorkspaceMenu() {
    els.workspaceMenu.classList.add('hidden');
    contextMenuWorkspaceId = null;
  }

  function openWorkspaceMenu(ws, x, y) {
    if (!ws) return;
    contextMenuWorkspaceId = ws.id;
    els.workspaceMenu.innerHTML = `
      <div class="context-menu-title">${escapeHtml(ws.label || ws.id)}</div>
      <button type="button" class="context-menu-item" data-ws-action="usage">📊 <span>Token usage &amp; plot</span></button>
      <button type="button" class="context-menu-item" data-ws-action="download-md">⬇ <span>Download conversations (.md)</span></button>
      <button type="button" class="context-menu-item" data-ws-action="download-json">⬇ <span>Download conversations (.json)</span></button>
      <div class="context-menu-sep"></div>
      <button type="button" class="context-menu-item" data-ws-action="archive">${ws.archived ? '📂' : '📦'} <span>${ws.archived ? 'Unarchive workspace' : 'Archive workspace'}</span></button>
      <div class="context-menu-sep"></div>
      <button type="button" class="context-menu-item danger" data-ws-action="delete">🗑 <span>Delete workspace…</span></button>`;
    els.workspaceMenu.classList.remove('hidden');
    const rect = els.workspaceMenu.getBoundingClientRect();
    const left = Math.max(8, Math.min(x, window.innerWidth - rect.width - 8));
    const top = Math.max(8, Math.min(y, window.innerHeight - rect.height - 8));
    els.workspaceMenu.style.left = `${left}px`;
    els.workspaceMenu.style.top = `${top}px`;
  }

  async function refreshAfterWorkspaceMutation() {
    await new Promise((resolve) => setTimeout(resolve, 550));
    await fetchState();
  }

  async function performWorkspaceAction(action) {
    const wsId = contextMenuWorkspaceId;
    if (!wsId) return;
    const ws = workspaceById(wsId);
    closeWorkspaceMenu();
    if (action === 'usage') {
      openUsageModal(wsId);
      return;
    }
    if (action === 'download-md') {
      triggerWorkspaceDownload(wsId, 'md');
      toast('Downloading workspace conversations (.md)', 'success');
      return;
    }
    if (action === 'download-json') {
      triggerWorkspaceDownload(wsId, 'json');
      toast('Downloading workspace conversations (.json)', 'success');
      return;
    }
    if (action === 'archive') {
      const nextArchived = !(ws?.archived);
      try {
        await api(`/api/workspaces/${encodeURIComponent(wsId)}/archive`, {
          method: 'POST',
          body: { archived: nextArchived },
        });
        if (nextArchived) {
          archivedExpanded = true;
          localStorage.setItem('herdr-chat-archived-open', '1');
        }
        toast(nextArchived ? 'Workspace archived' : 'Workspace unarchived', 'success');
        await refreshAfterWorkspaceMutation();
      } catch (err) {
        toast(err.message, 'error');
      }
      return;
    }
    if (action === 'delete') {
      const chats = state.chats.filter((c) => c.workspace_id === wsId);
      const label = ws?.label || wsId;
      const ok = confirm(`Delete workspace "${label}" and close its ${chats.length} agent pane${chats.length === 1 ? '' : 's'}?\n\nConversations and agent sessions will be removed from Herdr. Download conversations first if you need a copy.`);
      if (!ok) return;
      const selected = selectedChat();
      const selectedInWorkspace = Boolean(selected && selected.workspace_id === wsId);
      try {
        await api(`/api/workspaces/${encodeURIComponent(wsId)}`, { method: 'DELETE' });
        if (selectedInWorkspace) {
          selectedId = null;
          currentMessagesRevision = null;
          selectedMessages = [];
          localStorage.removeItem('herdr-chat-selected');
        }
        toast(`Workspace "${label}" deleted`, 'success');
        await refreshAfterWorkspaceMutation();
      } catch (err) {
        toast(err.message, 'error');
      }
    }
  }

  // ---------- Workspace usage modal ----------
  function formatBucketDuration(ms) {
    const m = Number(ms || 0);
    if (m < 3_600_000) return `${Math.max(1, Math.round(m / 60_000))}m`;
    if (m < 86_400_000) return `${Math.round(m / 3_600_000)}h`;
    if (m < 7 * 86_400_000) return `${Math.round(m / 86_400_000)}d`;
    if (m < 30 * 86_400_000) return `${Math.round(m / (7 * 86_400_000))}w`;
    return `${Math.round(m / (30 * 86_400_000))}mo`;
  }

  function formatPlotTime(ms, bucketMs) {
    const d = new Date(ms);
    if (Number.isNaN(d.getTime())) return '';
    if (bucketMs < 86_400_000) {
      return d.toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
    }
    if (bucketMs < 30 * 86_400_000) {
      return d.toLocaleDateString([], { month: 'short', day: 'numeric' });
    }
    return d.toLocaleDateString([], { year: 'numeric', month: 'short' });
  }

  const USAGE_SEGMENTS = [
    { key: 'input', color: '#4ea1ff', label: 'Input' },
    { key: 'cache_read', color: '#f0b429', label: 'Cache read' },
    { key: 'cache_write', color: '#b185db', label: 'Cache write' },
    { key: 'output', color: '#48c78e', label: 'Output' },
  ];

  function renderUsagePlotSvg(series, bucketMs) {
    const W = 920;
    const H = 260;
    const ml = 54;
    const mr = 14;
    const mt = 16;
    const mb = 36;
    const plotW = W - ml - mr;
    const plotH = H - mt - mb;
    const rawMax = Math.max(1, ...series.map((s) => Number(s.tokens) || 0));
    const maxValue = rawMax * 1.12;
    const n = series.length;
    const step = plotW / n;
    const barW = Math.max(2, Math.min(34, step * 0.72));
    const parts = [];
    for (let i = 0; i <= 4; i += 1) {
      const val = (maxValue * i) / 4;
      const y = mt + plotH - (plotH * i) / 4;
      parts.push(`<line x1="${ml}" y1="${y.toFixed(1)}" x2="${W - mr}" y2="${y.toFixed(1)}" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>`);
      parts.push(`<text x="${ml - 8}" y="${(y + 4).toFixed(1)}" text-anchor="end" fill="#7f95ab" font-size="10">${escapeHtml(formatCompactNumber(Math.round(val)))}</text>`);
    }
    series.forEach((s, i) => {
      const x = ml + i * step + (step - barW) / 2;
      const tokens = Number(s.tokens) || 0;
      const totalH = Math.max(0, (tokens / maxValue) * plotH);
      const baseY = mt + plotH;
      const segValues = USAGE_SEGMENTS.map((seg) => Number(s[seg.key]) || 0);
      const segSum = segValues.reduce((a, b) => a + b, 0);
      const tooltip = `${formatPlotTime(s.start, bucketMs)} — ${formatNumber(tokens)} tokens\n` +
        USAGE_SEGMENTS.map((seg) => `${seg.label}: ${formatNumber(s[seg.key] || 0)}`).join('\n') +
        `\nRequests: ${formatNumber(s.requests || 0)}`;
      const rects = [];
      if (segSum > 0 && totalH > 0) {
        let yCursor = baseY;
        USAGE_SEGMENTS.forEach((seg, idx) => {
          const h = (totalH * segValues[idx]) / segSum;
          if (h <= 0.05) return;
          yCursor -= h;
          rects.push(`<rect x="${x.toFixed(2)}" y="${yCursor.toFixed(2)}" width="${barW.toFixed(2)}" height="${h.toFixed(2)}" fill="${seg.color}" rx="${Math.min(2, barW / 4).toFixed(2)}"/>`);
        });
      } else if (totalH > 0) {
        rects.push(`<rect x="${x.toFixed(2)}" y="${(baseY - totalH).toFixed(2)}" width="${barW.toFixed(2)}" height="${totalH.toFixed(2)}" fill="#4ea1ff" rx="2"/>`);
      }
      parts.push(`<g><title>${escapeHtml(tooltip)}</title>${rects.join('') || `<rect x="${x.toFixed(2)}" y="${baseY - 1}" width="${barW.toFixed(2)}" height="1" fill="rgba(255,255,255,0.08)"/>`}</g>`);
    });
    const labelStride = Math.max(1, Math.ceil(n / 6));
    for (let i = 0; i < n; i += labelStride) {
      const x = ml + i * step + step / 2;
      parts.push(`<text x="${x.toFixed(1)}" y="${H - 12}" text-anchor="middle" fill="#7f95ab" font-size="10">${escapeHtml(formatPlotTime(series[i].start, bucketMs))}</text>`);
    }
    if (n > 0 && (n - 1) % labelStride !== 0) {
      const i = n - 1;
      const x = ml + i * step + step / 2;
      parts.push(`<text x="${x.toFixed(1)}" y="${H - 12}" text-anchor="end" fill="#7f95ab" font-size="10">${escapeHtml(formatPlotTime(series[i].start, bucketMs))}</text>`);
    }
    return `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Token usage over time">${parts.join('')}</svg>`;
  }

  function renderUsage() {
    const data = usageData;
    if (!data) return;
    const totals = data.totals || {};
    const series = data.series || [];
    const agents = data.agents || [];
    const bucketMs = data.bucket_ms || 0;
    els.usageTotals.innerHTML = [
      ['Total tokens', formatNumber(totals.tokens), 'all agents in range'],
      ['Input', formatNumber(totals.input), 'prompt tokens'],
      ['Output', formatNumber(totals.output), 'completion tokens'],
      ['Cache read', formatNumber(totals.cache_read), 'cache hits'],
      ['Cache write', formatNumber(totals.cache_write), 'cache writes'],
      ['Requests', formatNumber(totals.requests), 'assistant turns'],
      ['Agents', `${formatNumber(totals.used_agents)} / ${formatNumber(totals.agents)}`, 'with usage in range'],
    ].map(([label, value, sub]) => `<div class="usage-stat"><span class="label">${escapeHtml(label)}</span><span class="value" title="${escapeHtml(value)}">${escapeHtml(value)}</span><span class="sub">${escapeHtml(sub)}</span></div>`).join('');
    const hasSeries = series.length > 0 && series.some((s) => (Number(s.tokens) || 0) > 0);
    if (hasSeries) {
      els.usagePlotMeta.textContent = `${formatBucketDuration(bucketMs)} buckets · ${formatPlotTime(series[0].start, bucketMs)} → ${formatPlotTime(series[series.length - 1].start, bucketMs)}`;
      els.usagePlot.innerHTML = renderUsagePlotSvg(series, bucketMs);
      els.usageLegend.innerHTML = USAGE_SEGMENTS.map((seg) => `<span class="item"><span class="swatch" style="background:${seg.color}"></span>${escapeHtml(seg.label)}</span>`).join('');
    } else {
      els.usagePlotMeta.textContent = 'No usage in this range';
      els.usagePlot.innerHTML = '<div class="usage-empty">No token usage recorded in this range.</div>';
      els.usageLegend.innerHTML = '';
    }
    if (!agents.length) {
      els.usageAgentsBody.innerHTML = '<tr><td colspan="8" class="muted">No agents in this workspace</td></tr>';
    } else {
      els.usageAgentsBody.innerHTML = agents.map((a) => `<tr>
        <td class="agent-cell" title="${escapeHtml(a.title || a.agent_name || a.chat_id)}${a.model ? ` · ${escapeHtml(a.model)}` : ''}">${escapeHtml(a.title || a.chat_id)} <span class="muted">${escapeHtml(a.agent_name || '')}</span></td>
        <td>${escapeHtml(a.status || '')}</td>
        <td class="num">${formatNumber(a.requests)}</td>
        <td class="num">${formatNumber(a.input)}</td>
        <td class="num">${formatNumber(a.output)}</td>
        <td class="num">${formatNumber(a.cache_read)}</td>
        <td class="num">${formatNumber(a.cache_write)}</td>
        <td class="num"><strong>${formatNumber(a.tokens)}</strong></td>
      </tr>`).join('');
    }
    if (!series.length) {
      els.usageSeriesBody.innerHTML = '<tr><td colspan="7" class="muted">No usage in this range</td></tr>';
    } else {
      els.usageSeriesBody.innerHTML = series.map((row) => `<tr>
        <td title="${escapeHtml(row.iso || '')}">${escapeHtml(formatPlotTime(row.start, bucketMs))}</td>
        <td class="num">${formatNumber(row.requests)}</td>
        <td class="num">${formatNumber(row.input)}</td>
        <td class="num">${formatNumber(row.output)}</td>
        <td class="num">${formatNumber(row.cache_read)}</td>
        <td class="num">${formatNumber(row.cache_write)}</td>
        <td class="num"><strong>${formatNumber(row.tokens)}</strong></td>
      </tr>`).join('');
    }
  }

  async function loadUsage() {
    if (!usageWorkspaceId) return;
    els.usageError.classList.add('hidden');
    const params = new URLSearchParams();
    const range = els.usageRange.value || 'all';
    if (range !== 'all') {
      const span = range === '24h' ? 86_400_000 : range === '7d' ? 7 * 86_400_000 : 30 * 86_400_000;
      params.set('from_ms', String(Date.now() - span));
    }
    const qs = params.toString();
    try {
      const data = await api(`/api/workspaces/${encodeURIComponent(usageWorkspaceId)}/usage${qs ? `?${qs}` : ''}`);
      if (!usageWorkspaceId) return;
      usageData = data;
      renderUsage();
    } catch (err) {
      usageData = null;
      els.usageError.textContent = err.message || 'Failed to load usage';
      els.usageError.classList.remove('hidden');
      els.usageTotals.innerHTML = '';
      els.usagePlot.innerHTML = '<div class="usage-empty">Could not load usage.</div>';
      els.usageLegend.innerHTML = '';
      els.usageAgentsBody.innerHTML = '';
      els.usageSeriesBody.innerHTML = '';
    }
  }

  async function openUsageModal(workspaceId) {
    const ws = workspaceById(workspaceId);
    usageWorkspaceId = workspaceId;
    usageData = null;
    els.usageTitle.textContent = `Usage · ${ws?.label || workspaceId}`;
    els.usageRange.value = 'all';
    els.usageError.classList.add('hidden');
    els.usageTotals.innerHTML = '';
    els.usagePlotMeta.textContent = '';
    els.usagePlot.innerHTML = '<div class="usage-empty">Loading usage…</div>';
    els.usageLegend.innerHTML = '';
    els.usageAgentsBody.innerHTML = '<tr><td colspan="8" class="muted">Loading…</td></tr>';
    els.usageSeriesBody.innerHTML = '<tr><td colspan="7" class="muted">Loading…</td></tr>';
    openModal(els.usageModal);
    await loadUsage();
  }

  function exportUsageCsv() {
    if (!usageData) {
      toast('No usage data to export', 'error');
      return;
    }
    const ws = workspaceById(usageWorkspaceId);
    const series = usageData.series || [];
    const header = 'bucket_start_iso,bucket_start_ms,requests,input,output,cache_read,cache_write,tokens';
    const lines = series.map((row) => [
      row.iso || '',
      row.start,
      row.requests || 0,
      row.input || 0,
      row.output || 0,
      row.cache_read || 0,
      row.cache_write || 0,
      row.tokens || 0,
    ].join(','));
    const range = els.usageRange.value || 'all';
    downloadText(
      `usage-${safeDownloadName(ws?.label || usageWorkspaceId)}-${range}.csv`,
      `${header}\n${lines.join('\n')}${lines.length ? '\n' : ''}`,
      'text/csv',
    );
    toast('Usage CSV exported', 'success');
  }

  function exportUsageJson() {
    if (!usageData) {
      toast('No usage data to export', 'error');
      return;
    }
    const ws = workspaceById(usageWorkspaceId);
    const range = els.usageRange.value || 'all';
    downloadText(
      `usage-${safeDownloadName(ws?.label || usageWorkspaceId)}-${range}.json`,
      JSON.stringify(usageData, null, 2),
      'application/json',
    );
    toast('Usage JSON exported', 'success');
  }

  // ---------- Modals ----------
  function openModal(el) {
    el.classList.remove('hidden');
  }
  function closeModal(el) {
    el.classList.add('hidden');
  }
  function closeAllModals() {
    [els.usageModal, els.newTeamModal, els.newChatModal, els.networkModal, els.terminalModal, els.renameModal, els.settingsModal].forEach(closeModal);
    if (els.usageModal && !els.usageModal.classList.contains('hidden')) usageWorkspaceId = null;
    closeWorkspaceMenu();
  }

  function populateModelInputs() {
    const providerList = $('providerList');
    const modelList = $('modelList');
    const providers = modelsInfo.providers || [];
    providerList.innerHTML = providers
      .map((p) => `<option value="${escapeHtml(p.provider)}"></option>`)
      .join('');
    const models = [];
    for (const p of providers) {
      for (const m of p.models || []) {
        models.push(`${m.id}`);
      }
    }
    modelList.innerHTML = [...new Set(models)]
      .map((m) => `<option value="${escapeHtml(m)}"></option>`)
      .join('');
  }

  function workspaceOptions() {
    const options = ['<option value="__new__">＋ New workspace…</option>'];
    for (const ws of state.workspaces || []) {
      const cwd = ws.cwd ? ` · ${ws.cwd}` : '';
      options.push(`<option value="${escapeHtml(ws.id)}">${escapeHtml(ws.label)}${escapeHtml(cwd)}</option>`);
    }
    return options.join('');
  }

  function openNewChatModal() {
    els.newChatError.classList.add('hidden');
    els.newChatForm.reset();
    els.ncWorkspace.innerHTML = workspaceOptions();
    const firstExisting = (state.workspaces || []).find((w) => w.chat_count > 0) || (state.workspaces || [])[0];
    const defaults = settingsDefaults();
    els.ncWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ncCwd.value = firstExisting?.cwd || defaults.cwd || '/workspace';
    els.ncProvider.value = defaults.provider || '';
    els.ncModel.value = defaults.model || '';
    els.ncNetworkPolicy.value = defaults.network_policy || 'allowlist';
    els.ncAllow.value = (defaults.network_allow || []).join('\n');
    updateNewChatNetworkFields();
    els.ncWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ncWorkspaceLabel.value = '';
    els.ncAllowSkillTools.checked = false;
    populateModelInputs();
    populateTemplateSelect(els.ncTemplateSelect, 'chat');
    els.ncTemplateSelect.value = '';
    fetchTemplates().then(() => populateTemplateSelect(els.ncTemplateSelect, 'chat'));
    sessionSkills = [];
    skillPickerStates.delete(els.ncSkills);
    if (els.ncSkillUploadStatus) els.ncSkillUploadStatus.textContent = '';
    renderSkillsPicker(els.ncSkills, {});
    fetchSkills().then(() => {
      if (!els.newChatModal.classList.contains('hidden')) {
        renderSkillsPicker(els.ncSkills, { preserveSelection: true });
      }
    });
    openModal(els.newChatModal);
    setTimeout(() => els.ncTitle.focus(), 30);
  }

  function updateNewChatWorkspaceFields() {
    const isNew = els.ncWorkspace.value === '__new__';
    els.ncWorkspaceLabelWrap.classList.toggle('hidden', !isNew);
    const ws = (state.workspaces || []).find((w) => w.id === els.ncWorkspace.value);
    if (!isNew && ws?.cwd) els.ncCwd.value = ws.cwd;
    if (isNew && (!els.ncCwd.value || els.ncCwd.value === '/workspace')) els.ncCwd.value = '/workspace';
  }

  function updateNewChatNetworkFields() {
    els.ncAllowWrap.classList.toggle('hidden', els.ncNetworkPolicy.value !== 'allowlist');
  }

  async function submitNewChat(event) {
    event.preventDefault();
    els.newChatError.classList.add('hidden');
    const title = els.ncTitle.value.trim();
    if (!title) {
      els.newChatError.textContent = 'Please enter a chat title.';
      els.newChatError.classList.remove('hidden');
      return;
    }
    const workspaceId = els.ncWorkspace.value;
    const allow = els.ncAllow.value
      .split(/[\n,;]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    const payload = {
      title,
      workspace_id: workspaceId === '__new__' ? null : workspaceId,
      workspace_label: els.ncWorkspaceLabel.value.trim() || null,
      cwd: els.ncCwd.value.trim() || null,
      provider: els.ncProvider.value.trim() || null,
      model: els.ncModel.value.trim() || null,
      agent_name: els.ncAgentName.value.trim() || null,
      system_prompt: els.ncSystemPrompt.value.trim() || null,
      skills: selectedSkillIds(els.ncSkills),
      allow_skill_tools: Boolean(els.ncAllowSkillTools?.checked),
      network: {
        mode: els.ncNetworkPolicy.value,
        allow,
      },
    };
    els.ncSubmit.disabled = true;
    els.ncSubmit.textContent = 'Creating…';
    try {
      const result = await api('/api/chats', { method: 'POST', body: payload });
      closeModal(els.newChatModal);
      toast(`Created "${title}" — Pi is starting`, 'success');
      selectedId = result.chat_id;
      localStorage.setItem('herdr-chat-selected', selectedId);
      currentMessagesRevision = null;
      selectedMessages = [];
      await fetchState();
      selectChat(result.chat_id, { focusInput: true });
    } catch (err) {
      els.newChatError.textContent = err.message || 'Failed to create chat';
      els.newChatError.classList.remove('hidden');
    } finally {
      els.ncSubmit.disabled = false;
      els.ncSubmit.textContent = 'Create agent';
    }
  }

  function updateTeamMemberCount() {
    const count = els.teamAgentRows.querySelectorAll('[data-team-agent]').length;
    if (els.ntMemberCount) {
      els.ntMemberCount.textContent = `(${count}/${MAX_TEAM_MEMBERS} · mark one as master / main agent)`;
    }
    if (els.ntAddAgent) {
      els.ntAddAgent.disabled = count >= MAX_TEAM_MEMBERS;
    }
  }

  function addTeamAgentRow(opts = {}) {
    if (els.teamAgentRows.querySelectorAll('[data-team-agent]').length >= MAX_TEAM_MEMBERS) {
      toast(`A team can have at most ${MAX_TEAM_MEMBERS} agents`, 'error');
      return null;
    }
    const existingCount = els.teamAgentRows.querySelectorAll('[data-team-agent]').length;
    teamAgentRowSeq += 1;
    const rowId = `team-agent-${teamAgentRowSeq}`;
    const row = document.createElement('div');
    row.className = 'team-agent-row';
    row.setAttribute('data-team-agent', rowId);
    row.innerHTML = `
      <div class="team-agent-row-head">
        <label class="team-master-radio" title="The master/main agent coordinates the team">
          <input type="radio" name="teamMaster" value="${escapeHtml(rowId)}">
          <span>Master / main agent</span>
        </label>
        <button type="button" class="btn ghost small" data-remove-agent>Remove</button>
      </div>
      <div class="field-row">
        <label class="field">
          <span>Agent title</span>
          <input data-field="title" maxlength="80" placeholder="e.g. Frontend builder" autocomplete="off">
        </label>
        <label class="field">
          <span>Agent name (optional)</span>
          <input data-field="agent_name" maxlength="32" placeholder="auto-generated from title" autocomplete="off">
        </label>
      </div>
      <label class="field">
        <span>System prompt / role instructions</span>
        <textarea data-field="system_prompt" rows="2" placeholder="What should this agent focus on? e.g. You own frontend files and report to the master."></textarea>
      </label>`;
    els.teamAgentRows.appendChild(row);
    const titleInput = row.querySelector('[data-field="title"]');
    const nameInput = row.querySelector('[data-field="agent_name"]');
    const promptInput = row.querySelector('[data-field="system_prompt"]');
    titleInput.value = opts.title || `Member ${existingCount + 1}`;
    nameInput.value = opts.agent_name || '';
    promptInput.value = opts.system_prompt ?? DEFAULT_MEMBER_PROMPT;
    if (opts.master) {
      const radio = row.querySelector('input[name="teamMaster"]');
      radio.checked = true;
    }
    row.querySelector('[data-remove-agent]').addEventListener('click', () => {
      const rows = els.teamAgentRows.querySelectorAll('[data-team-agent]');
      if (rows.length <= 2) {
        toast('A team needs at least two agents', 'error');
        return;
      }
      const wasMaster = row.querySelector('input[name="teamMaster"]').checked;
      row.remove();
      if (wasMaster) {
        const firstRadio = els.teamAgentRows.querySelector('input[name="teamMaster"]');
        if (firstRadio) firstRadio.checked = true;
      }
      updateTeamMemberCount();
    });
    updateTeamMemberCount();
    return row;
  }

  function addTeamAgents(count) {
    const desired = Math.max(1, Number.parseInt(count, 10) || 1);
    const existing = els.teamAgentRows.querySelectorAll('[data-team-agent]').length;
    const remaining = Math.max(0, MAX_TEAM_MEMBERS - existing);
    if (!remaining) {
      toast(`A team can have at most ${MAX_TEAM_MEMBERS} agents`, 'error');
      return 0;
    }
    const toAdd = Math.min(desired, remaining);
    let firstRow = null;
    for (let i = 0; i < toAdd; i += 1) {
      const row = addTeamAgentRow({ title: `Member ${existing + i + 1}` });
      if (row && !firstRow) firstRow = row;
    }
    if (toAdd < desired) {
      toast(`Added ${toAdd} member(s); team limit is ${MAX_TEAM_MEMBERS} agents`, 'error');
    }
    updateTeamMemberCount();
    if (firstRow) {
      firstRow.querySelector('[data-field="title"]').focus();
    }
    return toAdd;
  }

  function openNewTeamModal() {
    els.newTeamError.classList.add('hidden');
    els.newTeamForm.reset();
    els.ntWorkspace.innerHTML = workspaceOptions();
    const firstExisting = (state.workspaces || []).find((w) => w.chat_count > 0) || (state.workspaces || [])[0];
    const defaults = settingsDefaults();
    els.ntWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ntCwd.value = firstExisting?.cwd || defaults.cwd || '/workspace';
    els.ntProvider.value = defaults.provider || '';
    els.ntModel.value = defaults.model || '';
    els.ntNetworkPolicy.value = defaults.network_policy || 'allowlist';
    els.ntAllow.value = (defaults.network_allow || []).join('\n');
    updateNewTeamNetworkFields();
    els.ntWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ntWorkspaceLabel.value = '';
    els.ntAllowSkillTools.checked = false;
    populateModelInputs();
    populateTemplateSelect(els.ntTemplateSelect, 'team');
    els.ntTemplateSelect.value = '';
    fetchTemplates().then(() => populateTemplateSelect(els.ntTemplateSelect, 'team'));
    sessionSkills = [];
    skillPickerStates.delete(els.ntSkills);
    if (els.ntSkillUploadStatus) els.ntSkillUploadStatus.textContent = '';
    renderSkillsPicker(els.ntSkills, {});
    fetchSkills().then(() => {
      if (!els.newTeamModal.classList.contains('hidden')) {
        renderSkillsPicker(els.ntSkills, { preserveSelection: true });
      }
    });
    els.teamAgentRows.innerHTML = '';
    teamAgentRowSeq = 0;
    if (els.ntAddCount) els.ntAddCount.value = '1';
    addTeamAgentRow({
      title: 'Lead',
      agent_name: '',
      system_prompt: 'You are the master/main agent. Break the user request into tasks, delegate to teammates using team_message, review their results, and deliver the final answer.',
      master: true,
    });
    addTeamAgentRow({
      title: 'Helper',
      agent_name: '',
      system_prompt: DEFAULT_MEMBER_PROMPT,
    });
    updateTeamMemberCount();
    openModal(els.newTeamModal);
    setTimeout(() => els.ntName.focus(), 30);
  }

  function updateNewTeamWorkspaceFields() {
    const isNew = els.ntWorkspace.value === '__new__';
    els.ntWorkspaceLabelWrap.classList.toggle('hidden', !isNew);
    const ws = (state.workspaces || []).find((w) => w.id === els.ntWorkspace.value);
    if (!isNew && ws?.cwd) els.ntCwd.value = ws.cwd;
    if (isNew && (!els.ntCwd.value || els.ntCwd.value === '/workspace')) els.ntCwd.value = '/workspace';
  }

  function updateNewTeamNetworkFields() {
    els.ntAllowWrap.classList.toggle('hidden', els.ntNetworkPolicy.value !== 'allowlist');
  }

  async function submitNewTeam(event) {
    event.preventDefault();
    els.newTeamError.classList.add('hidden');
    const name = els.ntName.value.trim();
    if (!name) {
      els.newTeamError.textContent = 'Please enter a team name.';
      els.newTeamError.classList.remove('hidden');
      return;
    }
    const rows = [...els.teamAgentRows.querySelectorAll('[data-team-agent]')];
    if (rows.length < 2) {
      els.newTeamError.textContent = 'A team needs at least two agents.';
      els.newTeamError.classList.remove('hidden');
      return;
    }
    if (rows.length > MAX_TEAM_MEMBERS) {
      els.newTeamError.textContent = `A team can have at most ${MAX_TEAM_MEMBERS} agents.`;
      els.newTeamError.classList.remove('hidden');
      return;
    }
    const agents = rows.map((row) => ({
      title: row.querySelector('[data-field="title"]').value.trim(),
      agent_name: row.querySelector('[data-field="agent_name"]').value.trim() || null,
      system_prompt: row.querySelector('[data-field="system_prompt"]').value.trim() || null,
      is_master: row.querySelector('input[name="teamMaster"]').checked,
    }));
    if (agents.some((a) => !a.title)) {
      els.newTeamError.textContent = 'Every agent needs a title.';
      els.newTeamError.classList.remove('hidden');
      return;
    }
    let masterCount = agents.filter((a) => a.is_master).length;
    if (masterCount === 0) {
      agents[0].is_master = true;
      masterCount = 1;
    }
    if (masterCount !== 1) {
      els.newTeamError.textContent = 'Mark exactly one agent as the master / main agent.';
      els.newTeamError.classList.remove('hidden');
      return;
    }
    const workspaceId = els.ntWorkspace.value;
    const allow = els.ntAllow.value
      .split(/[\n,;]+/)
      .map((v) => v.trim())
      .filter(Boolean);
    const payload = {
      name,
      workspace_id: workspaceId === '__new__' ? null : workspaceId,
      workspace_label: els.ntWorkspaceLabel.value.trim() || null,
      cwd: els.ntCwd.value.trim() || null,
      provider: els.ntProvider.value.trim() || null,
      model: els.ntModel.value.trim() || null,
      network: {
        mode: els.ntNetworkPolicy.value,
        allow,
      },
      skills: selectedSkillIds(els.ntSkills),
      allow_skill_tools: Boolean(els.ntAllowSkillTools?.checked),
      agents,
    };
    els.ntSubmit.disabled = true;
    els.ntSubmit.textContent = 'Creating team…';
    try {
      const result = await api('/api/teams', { method: 'POST', body: payload });
      closeModal(els.newTeamModal);
      const master = (result.agents || []).find((a) => a.is_master) || (result.agents || [])[0];
      toast(`Team "${name}" created with ${agents.length} agents`, 'success');
      if (master) {
        selectedId = master.chat_id;
        localStorage.setItem('herdr-chat-selected', selectedId);
      }
      currentMessagesRevision = null;
      selectedMessages = [];
      await fetchState();
      if (master) {
        selectChat(master.chat_id, { focusInput: true });
      }
    } catch (err) {
      els.newTeamError.textContent = err.message || 'Failed to create team';
      els.newTeamError.classList.remove('hidden');
    } finally {
      els.ntSubmit.disabled = false;
      els.ntSubmit.textContent = 'Create team';
    }
  }

  function openRenameModal() {
    const chat = selectedChat();
    if (!chat) return;
    els.renameInput.value = chat.title;
    openModal(els.renameModal);
    setTimeout(() => {
      els.renameInput.focus();
      els.renameInput.select();
    }, 30);
  }

  async function submitRename(event) {
    event.preventDefault();
    const chat = selectedChat();
    if (!chat) return;
    const title = els.renameInput.value.trim();
    if (!title) return;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}`, {
        method: 'PATCH',
        body: { title },
      });
      closeModal(els.renameModal);
      toast('Chat renamed', 'success');
      fetchState();
    } catch (err) {
      toast(err.message, 'error');
    }
  }

  async function openNetworkModal() {
    const chat = selectedChat();
    if (!chat) return;
    networkModalChatId = chat.id;
    els.networkError.classList.add('hidden');
    openModal(els.networkModal);
    await loadNetworkModal();
  }

  async function loadNetworkModal() {
    const chatId = networkModalChatId;
    if (!chatId) return;
    try {
      const data = await api(`/api/chats/${encodeURIComponent(chatId)}/network`);
      const network = data.network || { mode: 'allowlist', allow: [] };
      for (const radio of document.querySelectorAll('input[name="netPolicy"]')) {
        radio.checked = radio.value === network.mode;
      }
      els.netAllow.value = (network.allow || []).join('\n');
      updateNetworkAllowVisibility();
      els.networkInfo.innerHTML = [
        `<span class="chip">Backend: ${escapeHtml(data.backend || 'egress-proxy')}</span>`,
        `<span class="chip">Proxy: ${escapeHtml(data.proxy_host || '')}:${escapeHtml(String(data.proxy_port || ''))}</span>`,
        `<span class="chip">Chat: ${escapeHtml(chatId)}</span>`,
      ].join('');
      renderNetworkLog(data.access_log || []);
    } catch (err) {
      els.networkError.textContent = err.message;
      els.networkError.classList.remove('hidden');
    }
  }

  function updateNetworkAllowVisibility() {
    const selected = document.querySelector('input[name="netPolicy"]:checked')?.value || 'allowlist';
    els.netAllowWrap.classList.toggle('hidden', selected !== 'allowlist');
  }

  function renderNetworkLog(entries) {
    if (!entries.length) {
      els.networkLogBody.innerHTML = '<tr><td colspan="4" class="muted">No proxy activity yet</td></tr>';
      return;
    }
    els.networkLogBody.innerHTML = entries
      .map((entry) => {
        const ts = entry.ts ? formatTime(entry.ts) : '';
        const host = entry.host ? `${entry.host}${entry.port ? `:${entry.port}` : ''}` : '';
        const allowed = entry.allowed === true;
        return `<tr>
          <td>${escapeHtml(ts)}</td>
          <td>${escapeHtml(host || '—')}</td>
          <td class="${allowed ? 'log-ok' : 'log-denied'}">${allowed ? 'allowed' : 'denied'}</td>
          <td>${escapeHtml(entry.policy || entry.reason || '')}</td>
        </tr>`;
      })
      .join('');
  }

  async function saveNetworkPolicy() {
    const chatId = networkModalChatId;
    if (!chatId) return;
    const mode = document.querySelector('input[name="netPolicy"]:checked')?.value || 'allowlist';
    const allow = els.netAllow.value
      .split(/[\n,;]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    els.saveNetworkBtn.disabled = true;
    els.networkError.classList.add('hidden');
    try {
      await api(`/api/chats/${encodeURIComponent(chatId)}/network`, {
        method: 'PUT',
        body: { mode, allow },
      });
      toast('Network policy updated live', 'success');
      await loadNetworkModal();
      fetchState();
    } catch (err) {
      els.networkError.textContent = err.message;
      els.networkError.classList.remove('hidden');
    } finally {
      els.saveNetworkBtn.disabled = false;
    }
  }

  async function openTerminalModal() {
    const chat = selectedChat();
    if (!chat) return;
    terminalModalChatId = chat.id;
    els.terminalError.classList.add('hidden');
    els.terminalText.textContent = 'Loading terminal…';
    openModal(els.terminalModal);
    await refreshTerminalModal();
  }

  async function refreshTerminalModal() {
    const chatId = terminalModalChatId;
    if (!chatId) return;
    try {
      const data = await api(`/api/chats/${encodeURIComponent(chatId)}/terminal?lines=180`);
      els.terminalText.textContent = data.text || '(terminal is empty)';
      els.terminalText.scrollTop = els.terminalText.scrollHeight;
      els.terminalError.classList.add('hidden');
    } catch (err) {
      els.terminalError.textContent = err.message;
      els.terminalError.classList.remove('hidden');
      els.terminalText.textContent = '';
    }
  }

  // ---------- Templates ----------
  function populateTemplateSelect(select, kind) {
    if (!select) return;
    const current = select.value;
    const list = (templates || []).filter((t) => t.kind === kind);
    select.innerHTML = '<option value="">— No template —</option>' + list.map((t) => `<option value="${escapeHtml(t.id)}">${escapeHtml(t.name)}</option>`).join('');
    if (current && list.some((t) => t.id === current)) select.value = current;
  }

  function splitListInput(value) {
    return String(value || '')
      .split(/[\n,;]+/)
      .map((v) => v.trim())
      .filter(Boolean);
  }

  function collectChatTemplateData() {
    return {
      title: els.ncTitle.value.trim(),
      cwd: els.ncCwd.value.trim() || null,
      provider: els.ncProvider.value.trim() || null,
      model: els.ncModel.value.trim() || null,
      agent_name: els.ncAgentName.value.trim() || null,
      system_prompt: els.ncSystemPrompt.value.trim() || null,
      skills: selectedSkillIds(els.ncSkills),
      allow_skill_tools: Boolean(els.ncAllowSkillTools?.checked),
      network: {
        mode: els.ncNetworkPolicy.value || 'allowlist',
        allow: splitListInput(els.ncAllow.value),
      },
    };
  }

  function applyChatTemplateToForm(tpl) {
    const d = tpl.data || {};
    if (typeof d.title === 'string') els.ncTitle.value = d.title;
    if (typeof d.cwd === 'string') els.ncCwd.value = d.cwd;
    if (typeof d.provider === 'string') els.ncProvider.value = d.provider;
    if (typeof d.model === 'string') els.ncModel.value = d.model;
    if (typeof d.agent_name === 'string') els.ncAgentName.value = d.agent_name;
    if (typeof d.system_prompt === 'string') els.ncSystemPrompt.value = d.system_prompt;
    if (typeof d.allow_skill_tools === 'boolean' && els.ncAllowSkillTools) els.ncAllowSkillTools.checked = d.allow_skill_tools;
    if (d.network && typeof d.network === 'object') {
      els.ncNetworkPolicy.value = d.network.mode || 'allowlist';
      els.ncAllow.value = (Array.isArray(d.network.allow) ? d.network.allow : []).join('\n');
      updateNewChatNetworkFields();
    }
    if (Array.isArray(d.skills)) applySkillSelectionToPicker(els.ncSkills, d.skills);
  }

  function collectTeamTemplateData() {
    const agents = [...els.teamAgentRows.querySelectorAll('[data-team-agent]')].map((row) => ({
      title: row.querySelector('[data-field="title"]').value.trim(),
      agent_name: row.querySelector('[data-field="agent_name"]').value.trim() || null,
      system_prompt: row.querySelector('[data-field="system_prompt"]').value.trim() || null,
      is_master: row.querySelector('input[name="teamMaster"]').checked,
    }));
    return {
      name: els.ntName.value.trim(),
      cwd: els.ntCwd.value.trim() || null,
      provider: els.ntProvider.value.trim() || null,
      model: els.ntModel.value.trim() || null,
      network: {
        mode: els.ntNetworkPolicy.value || 'allowlist',
        allow: splitListInput(els.ntAllow.value),
      },
      skills: selectedSkillIds(els.ntSkills),
      allow_skill_tools: Boolean(els.ntAllowSkillTools?.checked),
      agents,
    };
  }

  function applyTeamTemplateToForm(tpl) {
    const d = tpl.data || {};
    if (typeof d.name === 'string') els.ntName.value = d.name;
    if (typeof d.cwd === 'string') els.ntCwd.value = d.cwd;
    if (typeof d.provider === 'string') els.ntProvider.value = d.provider;
    if (typeof d.model === 'string') els.ntModel.value = d.model;
    if (typeof d.allow_skill_tools === 'boolean' && els.ntAllowSkillTools) els.ntAllowSkillTools.checked = d.allow_skill_tools;
    if (d.network && typeof d.network === 'object') {
      els.ntNetworkPolicy.value = d.network.mode || 'allowlist';
      els.ntAllow.value = (Array.isArray(d.network.allow) ? d.network.allow : []).join('\n');
      updateNewTeamNetworkFields();
    }
    if (Array.isArray(d.agents) && d.agents.length) {
      const list = d.agents.slice(0, MAX_TEAM_MEMBERS);
      els.teamAgentRows.innerHTML = '';
      teamAgentRowSeq = 0;
      const masterIdx = Math.max(0, list.findIndex((a) => a && a.is_master));
      list.forEach((agent, idx) => {
        const data = agent && typeof agent === 'object' ? agent : {};
        addTeamAgentRow({
          title: data.title || `Agent ${idx + 1}`,
          agent_name: data.agent_name || '',
          system_prompt: data.system_prompt ?? DEFAULT_MEMBER_PROMPT,
          master: idx === masterIdx,
        });
      });
      if (!els.teamAgentRows.querySelector('input[name="teamMaster"]:checked')) {
        const firstRadio = els.teamAgentRows.querySelector('input[name="teamMaster"]');
        if (firstRadio) firstRadio.checked = true;
      }
      updateTeamMemberCount();
    }
    if (Array.isArray(d.skills)) applySkillSelectionToPicker(els.ntSkills, d.skills);
  }

  async function saveTemplate(kind) {
    const isChat = kind === 'chat';
    const suggested = isChat
      ? (els.ncTitle.value.trim() || (els.ncModel.value.trim() ? `Agent · ${els.ncModel.value.trim()}` : 'Agent template'))
      : (els.ntName.value.trim() || 'Agent team template');
    const raw = window.prompt(`Save this ${isChat ? 'agent' : 'team'} configuration as a template.\n\nTemplate name:`, suggested);
    if (raw === null) return;
    const name = raw.trim();
    if (!name) {
      toast('Template name cannot be empty', 'error');
      return;
    }
    const data = isChat ? collectChatTemplateData() : collectTeamTemplateData();
    if (!isChat && (!Array.isArray(data.agents) || data.agents.length < 2)) {
      toast('Add at least two agents before saving a team template', 'error');
      return;
    }
    try {
      const result = await api('/api/templates', { method: 'POST', body: { name, kind, data } });
      await fetchTemplates();
      const select = isChat ? els.ncTemplateSelect : els.ntTemplateSelect;
      populateTemplateSelect(select, kind);
      if (result.template?.id) select.value = result.template.id;
      toast(`Saved template "${name}"`, 'success');
    } catch (err) {
      toast(err.message || 'Failed to save template', 'error');
    }
  }

  async function loadTemplate(kind) {
    const isChat = kind === 'chat';
    const select = isChat ? els.ncTemplateSelect : els.ntTemplateSelect;
    const tpl = templates.find((t) => t.id === select.value);
    if (!tpl) {
      toast('Choose a template first', 'error');
      return;
    }
    await fetchSkills();
    if (isChat) applyChatTemplateToForm(tpl);
    else applyTeamTemplateToForm(tpl);
    toast(`Loaded template "${tpl.name}"`, 'success');
  }

  async function deleteTemplate(kind) {
    const isChat = kind === 'chat';
    const select = isChat ? els.ncTemplateSelect : els.ntTemplateSelect;
    const tpl = templates.find((t) => t.id === select.value);
    if (!tpl) {
      toast('Choose a template to delete', 'error');
      return;
    }
    if (!confirm(`Delete template "${tpl.name}"?`)) return;
    try {
      await api(`/api/templates/${encodeURIComponent(tpl.id)}`, { method: 'DELETE' });
      await fetchTemplates();
      populateTemplateSelect(select, kind);
      select.value = '';
      toast(`Deleted template "${tpl.name}"`, 'success');
    } catch (err) {
      toast(err.message || 'Failed to delete template', 'error');
    }
  }

  // ---------- Settings ----------
  function updateSettingsNetworkFields() {
    els.settingsAllowWrap.classList.toggle('hidden', els.settingsNetworkPolicy.value !== 'allowlist');
  }

  function fillSettingsForm() {
    const d = settingsDefaults();
    els.settingsProvider.value = d.provider || '';
    els.settingsModel.value = d.model || '';
    els.settingsCwd.value = d.cwd || '/workspace';
    els.settingsNetworkPolicy.value = d.network_policy || 'allowlist';
    els.settingsAllow.value = (d.network_allow || []).join('\n');
    updateSettingsNetworkFields();
  }

  function renderSettingsSkillsList() {
    if (!els.settingsSkillsList) return;
    if (!availableSkills.length) {
      els.settingsSkillsList.innerHTML = '<span class="skill-empty">No skills in library. Upload an archive or add a folder with SKILL.md to ./skills.</span>';
      return;
    }
    els.settingsSkillsList.innerHTML = availableSkills.map((skill) => `
      <div class="settings-skill-row">
        <div class="settings-skill-main">
          <strong>📁 ${escapeHtml(skill.name || skill.id)} <span class="muted">· ${escapeHtml(skill.id)}</span></strong>
          <small>${escapeHtml(skill.description || '')}</small>
        </div>
        <button type="button" class="btn ghost small danger" data-skill-delete="${escapeHtml(skill.id)}" title="Delete skill from library">Delete</button>
      </div>`).join('');
  }

  async function openSettingsModal() {
    els.settingsError.classList.add('hidden');
    els.settingsSkillStatus.textContent = '';
    populateModelInputs();
    fillSettingsForm();
    renderSettingsSkillsList();
    openModal(els.settingsModal);
    fetchSkills(true).then(() => {
      if (!els.settingsModal.classList.contains('hidden')) renderSettingsSkillsList();
    });
  }

  async function submitSettings(event) {
    event.preventDefault();
    els.settingsError.classList.add('hidden');
    els.settingsSaveBtn.disabled = true;
    try {
      const payload = {
        defaults: {
          provider: els.settingsProvider.value.trim(),
          model: els.settingsModel.value.trim(),
          cwd: els.settingsCwd.value.trim(),
          network_policy: els.settingsNetworkPolicy.value,
          network_allow: splitListInput(els.settingsAllow.value),
        },
      };
      const data = await api('/api/settings', { method: 'PUT', body: payload });
      if (data && data.defaults) appSettings = data;
      await fetchModels();
      fillSettingsForm();
      toast('Default settings saved', 'success');
    } catch (err) {
      els.settingsError.textContent = err.message || 'Failed to save settings';
      els.settingsError.classList.remove('hidden');
    } finally {
      els.settingsSaveBtn.disabled = false;
    }
  }

  async function uploadSettingsSkill(file) {
    if (!file) return;
    const form = new FormData();
    form.append('file', file, file.name);
    els.settingsSkillStatus.textContent = 'Uploading to skill library…';
    try {
      const result = await api('/api/skills/upload?save=true', { method: 'POST', body: form });
      const uploaded = result.skills || [];
      if (!uploaded.length) throw new Error('No skills were found in the uploaded archive');
      await fetchSkills(true);
      renderSettingsSkillsList();
      const message = `${uploaded.length} skill${uploaded.length === 1 ? '' : 's'} added to library: ${uploaded.map((s) => s.name || skillLabel(s.id)).join(', ')}`;
      els.settingsSkillStatus.textContent = message;
      toast(message, 'success');
    } catch (err) {
      els.settingsSkillStatus.textContent = '';
      els.settingsError.textContent = err.message || 'Skill upload failed';
      els.settingsError.classList.remove('hidden');
    } finally {
      els.settingsSkillUpload.value = '';
    }
  }

  async function deleteSettingsSkill(id) {
    if (!id) return;
    if (!confirm(`Delete skill "${id}" from the library? Existing chats keep their runtime copy.`)) return;
    try {
      await api(`/api/skills?id=${encodeURIComponent(id)}`, { method: 'DELETE' });
      sessionSkills = sessionSkills.filter((s) => s.id !== id);
      await fetchSkills(true);
      renderSettingsSkillsList();
      toast(`Deleted skill "${id}"`, 'success');
    } catch (err) {
      els.settingsError.textContent = err.message || 'Failed to delete skill';
      els.settingsError.classList.remove('hidden');
    }
  }

  // ---------- Event wiring ----------
  function bindEvents() {
    $('newChatBtn').addEventListener('click', openNewChatModal);
    $('emptyNewChatBtn').addEventListener('click', openNewChatModal);
    els.settingsBtn.addEventListener('click', openSettingsModal);
    els.ncSkillUpload.addEventListener('change', () => {
      if (els.ncSkillUpload.files && els.ncSkillUpload.files.length) uploadSkillArchive('nc');
    });
    els.ntSkillUpload.addEventListener('change', () => {
      if (els.ntSkillUpload.files && els.ntSkillUpload.files.length) uploadSkillArchive('nt');
    });
    els.ncTemplateLoad.addEventListener('click', () => loadTemplate('chat'));
    els.ncTemplateSave.addEventListener('click', () => saveTemplate('chat'));
    els.ncTemplateDelete.addEventListener('click', () => deleteTemplate('chat'));
    els.ntTemplateLoad.addEventListener('click', () => loadTemplate('team'));
    els.ntTemplateSave.addEventListener('click', () => saveTemplate('team'));
    els.ntTemplateDelete.addEventListener('click', () => deleteTemplate('team'));
    $('newTeamBtn').addEventListener('click', openNewTeamModal);
    $('emptyNewTeamBtn').addEventListener('click', openNewTeamModal);
    els.searchInput.addEventListener('input', () => {
      searchQuery = els.searchInput.value;
      renderSidebar();
    });

    els.chatList.addEventListener('click', (event) => {
      const menuBtn = event.target.closest('[data-ws-menu]');
      if (menuBtn) {
        event.preventDefault();
        event.stopPropagation();
        const wsId = menuBtn.getAttribute('data-ws-menu');
        const ws = workspaceById(wsId);
        const rect = menuBtn.getBoundingClientRect();
        openWorkspaceMenu(ws, rect.left, rect.bottom + 4);
        return;
      }
      const archivedToggle = event.target.closest('[data-archived-toggle]');
      if (archivedToggle) {
        archivedExpanded = !archivedExpanded;
        localStorage.setItem('herdr-chat-archived-open', archivedExpanded ? '1' : '0');
        renderSidebar();
        return;
      }
      const toggle = event.target.closest('[data-ws-toggle]');
      if (toggle) {
        const ws = toggle.getAttribute('data-ws-toggle');
        if (collapsedWorkspaces.has(ws)) collapsedWorkspaces.delete(ws);
        else collapsedWorkspaces.add(ws);
        localStorage.setItem('herdr-chat-collapsed', JSON.stringify([...collapsedWorkspaces]));
        renderSidebar();
        return;
      }
      const row = event.target.closest('[data-chat-id]');
      if (row) {
        selectChat(row.getAttribute('data-chat-id'));
      }
    });
    els.chatList.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      const row = event.target.closest('[data-chat-id]');
      if (row) {
        event.preventDefault();
        selectChat(row.getAttribute('data-chat-id'));
      }
    });
    els.chatList.addEventListener('contextmenu', (event) => {
      const groupEl = event.target.closest('.workspace-group');
      if (!groupEl) return;
      const wsId = groupEl.getAttribute('data-ws');
      const ws = workspaceById(wsId);
      if (!ws) return;
      event.preventDefault();
      openWorkspaceMenu(ws, event.clientX, event.clientY);
    });
    els.chatList.addEventListener('scroll', closeWorkspaceMenu, true);
    window.addEventListener('resize', closeWorkspaceMenu);
    els.workspaceMenu.addEventListener('click', (event) => {
      const item = event.target.closest('[data-ws-action]');
      if (!item) return;
      event.preventDefault();
      performWorkspaceAction(item.getAttribute('data-ws-action'));
    });
    els.usageRange.addEventListener('change', loadUsage);
    els.usageRefreshBtn.addEventListener('click', loadUsage);
    els.usageExportCsv.addEventListener('click', exportUsageCsv);
    els.usageExportJson.addEventListener('click', exportUsageJson);

    els.backBtn.addEventListener('click', () => {
      document.body.classList.add('sidebar-open');
    });

    els.composer.addEventListener('submit', (event) => {
      event.preventDefault();
      sendMessage(els.messageInput.value);
    });
    els.imageInput.addEventListener('change', () => {
      if (els.imageInput.files && els.imageInput.files.length) addImageFiles(els.imageInput.files);
    });
    els.attachPreview.addEventListener('click', (event) => {
      const rm = event.target.closest('[data-remove-attachment]');
      if (!rm) return;
      const id = rm.getAttribute('data-remove-attachment');
      pendingAttachments = pendingAttachments.filter((item) => item.id !== id);
      renderAttachPreview();
    });
    els.messageInput.addEventListener('input', autoGrowTextarea);
    els.messageInput.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
        event.preventDefault();
        sendMessage(els.messageInput.value);
      }
    });
    els.pauseBtn.addEventListener('click', pauseChat);
    els.cancelBtn.addEventListener('click', cancelChat);

    els.messages.addEventListener('click', (event) => {
      const quick = event.target.closest('[data-quick]');
      if (quick) {
        sendMessage(quick.getAttribute('data-quick'));
      }
    });

    els.keyBar.addEventListener('click', (event) => {
      const btn = event.target.closest('[data-key]');
      if (btn) sendKeys(btn.getAttribute('data-key'));
    });
    $('keyBarTerminal').addEventListener('click', openTerminalModal);

    $('networkBtn').addEventListener('click', openNetworkModal);
    $('terminalBtn').addEventListener('click', openTerminalModal);
    $('renameBtn').addEventListener('click', openRenameModal);
    $('deleteBtn').addEventListener('click', deleteSelectedChat);

    // Modal close handlers
    document.addEventListener('click', (event) => {
      if (!event.target.closest('#workspaceMenu') && !event.target.closest('[data-ws-menu]')) {
        closeWorkspaceMenu();
      }
      const closer = event.target.closest('[data-close]');
      if (closer) {
        const target = $(closer.getAttribute('data-close'));
        if (target) {
          closeModal(target);
          if (target === els.usageModal) usageWorkspaceId = null;
        }
        return;
      }
      if (event.target.classList?.contains('modal-backdrop')) {
        if (event.target === els.usageModal) usageWorkspaceId = null;
        closeModal(event.target);
      }
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        if (!els.workspaceMenu.classList.contains('hidden')) {
          closeWorkspaceMenu();
          return;
        }
        if (!els.usageModal.classList.contains('hidden') || !els.networkModal.classList.contains('hidden') || !els.terminalModal.classList.contains('hidden')
          || !els.newChatModal.classList.contains('hidden') || !els.newTeamModal.classList.contains('hidden')
          || !els.renameModal.classList.contains('hidden') || !els.settingsModal.classList.contains('hidden')) {
          closeAllModals();
        } else if (selectedId) {
          document.body.classList.add('sidebar-open');
        }
      }
    });

    els.newChatForm.addEventListener('submit', submitNewChat);
    els.ncWorkspace.addEventListener('change', updateNewChatWorkspaceFields);
    els.ncNetworkPolicy.addEventListener('change', updateNewChatNetworkFields);

    bindSkillPicker(els.ncSkills);
    bindSkillPicker(els.ntSkills);

    els.newTeamForm.addEventListener('submit', submitNewTeam);
    els.ntWorkspace.addEventListener('change', updateNewTeamWorkspaceFields);
    els.ntNetworkPolicy.addEventListener('change', updateNewTeamNetworkFields);
    els.ntAddAgent.addEventListener('click', () => {
      const count = Number.parseInt(els.ntAddCount?.value, 10) || 1;
      addTeamAgents(count);
      if (els.ntAddCount) els.ntAddCount.value = '1';
    });
    els.teamBar.addEventListener('click', (event) => {
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const members = teamMembersFor(chat);
      const layout = teamLayout(chat.team_id, members);
      if (event.target.closest('[data-team-restore]')) {
        layout.maximized = null;
        saveTeamLayout(chat.team_id, layout);
        renderTeamView(chat);
        return;
      }
      if (event.target.closest('[data-team-show-all]')) {
        layout.hidden = [];
        saveTeamLayout(chat.team_id, layout);
        renderTeamView(chat);
        return;
      }
      const btn = event.target.closest('[data-team-toggle]');
      if (!btn) return;
      const id = btn.getAttribute('data-team-toggle');
      const willHide = !layout.hidden.includes(id);
      setTeamPaneHidden(chat.team_id, id, willHide);
      const updated = teamLayout(chat.team_id, members);
      if (willHide && selectedId === id) {
        const next = orderedTeamMembers(chat).find((m) => m.id !== id && !updated.hidden.includes(m.id));
        if (next) {
          selectChat(next.id);
          return;
        }
      }
      renderTeamView(chat);
    });
    els.teamPanes.addEventListener('click', (event) => {
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const maxBtn = event.target.closest('[data-team-maximize]');
      if (maxBtn) {
        const id = maxBtn.getAttribute('data-team-maximize');
        if (!id) return;
        const layout = teamLayout(chat.team_id, teamMembersFor(chat));
        layout.maximized = layout.maximized === id ? null : id;
        if (layout.maximized) {
          layout.hidden = layout.hidden.filter((x) => x !== id);
          saveTeamLayout(chat.team_id, layout);
          if (id !== selectedId) selectChat(id);
          else renderTeamView(chat);
        } else {
          saveTeamLayout(chat.team_id, layout);
          renderTeamView(chat);
        }
        return;
      }
      const hideBtn = event.target.closest('[data-team-hide]');
      if (hideBtn) {
        const id = hideBtn.getAttribute('data-team-hide');
        if (!id) return;
        setTeamPaneHidden(chat.team_id, id, true);
        const layout = teamLayout(chat.team_id, teamMembersFor(chat));
        if (selectedId === id) {
          const next = orderedTeamMembers(chat).find((m) => m.id !== id && !layout.hidden.includes(m.id));
          if (next) {
            selectChat(next.id);
            return;
          }
        }
        renderTeamView(chat);
        return;
      }
      if (event.target.closest('a,button,input,textarea,summary,pre,img')) return;
      const pane = event.target.closest('[data-team-pane]');
      if (!pane) return;
      const id = pane.getAttribute('data-team-pane');
      if (id && id !== selectedId) selectChat(id);
    });
    els.teamPanes.addEventListener('dblclick', (event) => {
      if (event.target.closest('button,a,input,textarea,summary,pre,img')) return;
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const pane = event.target.closest('[data-team-pane]');
      if (!pane) return;
      const id = pane.getAttribute('data-team-pane');
      if (!id) return;
      const layout = teamLayout(chat.team_id, teamMembersFor(chat));
      if (layout.maximized === id) {
        layout.maximized = null;
      } else {
        layout.maximized = id;
        layout.hidden = layout.hidden.filter((x) => x !== id);
      }
      saveTeamLayout(chat.team_id, layout);
      if (id !== selectedId) selectChat(id);
      else renderTeamView(chat);
    });
    els.teamPanes.addEventListener('dragstart', (event) => {
      if (event.target.closest('button,a,input,textarea,summary,pre,img')) {
        event.preventDefault();
        return;
      }
      const pane = event.target.closest('[data-team-pane]');
      if (!pane) return;
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const layout = teamLayout(chat.team_id, teamMembersFor(chat));
      if (layout.maximized) {
        event.preventDefault();
        return;
      }
      const id = pane.getAttribute('data-team-pane');
      if (!id) return;
      teamDragId = id;
      try {
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', id);
      } catch (err) {
        // Some browsers restrict custom drag data; the id is kept in memory.
      }
      pane.classList.add('dragging');
    });
    els.teamPanes.addEventListener('dragover', (event) => {
      if (!teamDragId) return;
      const target = event.target.closest('[data-team-pane]');
      if (!target) return;
      const targetId = target.getAttribute('data-team-pane');
      if (!targetId || targetId === teamDragId) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = 'move';
      els.teamPanes.querySelectorAll('.team-pane.drop-before,.team-pane.drop-after').forEach((pane) => {
        pane.classList.remove('drop-before', 'drop-after');
        delete pane.dataset.dropPlace;
      });
      const rect = target.getBoundingClientRect();
      const singleColumn = rect.width >= 520 || window.matchMedia('(max-width: 720px)').matches;
      const place = singleColumn
        ? (event.clientY < rect.top + rect.height / 2 ? 'before' : 'after')
        : (event.clientX < rect.left + rect.width / 2 ? 'before' : 'after');
      target.classList.add(place === 'before' ? 'drop-before' : 'drop-after');
      target.dataset.dropPlace = place;
    });
    els.teamPanes.addEventListener('drop', (event) => {
      if (!teamDragId) return;
      const target = event.target.closest('[data-team-pane]');
      if (!target) return;
      event.preventDefault();
      const targetId = target.getAttribute('data-team-pane');
      const draggedId = teamDragId;
      const place = target.dataset.dropPlace || 'before';
      const chat = selectedChat();
      const clearDrag = () => {
        teamDragId = null;
        els.teamPanes.querySelectorAll('.team-pane').forEach((pane) => {
          pane.classList.remove('dragging', 'drop-before', 'drop-after');
          delete pane.dataset.dropPlace;
        });
      };
      if (!chat?.team_id || !targetId || targetId === draggedId) {
        clearDrag();
        return;
      }
      const layout = teamLayout(chat.team_id, teamMembersFor(chat));
      const order = layout.order.filter((id) => id !== draggedId);
      let idx = order.indexOf(targetId);
      if (idx < 0) idx = order.length;
      if (place === 'after') idx += 1;
      order.splice(idx, 0, draggedId);
      layout.order = order;
      saveTeamLayout(chat.team_id, layout);
      clearDrag();
      renderTeamView(chat);
    });
    els.teamPanes.addEventListener('dragend', () => {
      teamDragId = null;
      els.teamPanes.querySelectorAll('.team-pane').forEach((pane) => {
        pane.classList.remove('dragging', 'drop-before', 'drop-after');
        delete pane.dataset.dropPlace;
      });
    });

    els.renameForm.addEventListener('submit', submitRename);

    document.querySelectorAll('input[name="netPolicy"]').forEach((radio) => {
      radio.addEventListener('change', updateNetworkAllowVisibility);
    });
    els.saveNetworkBtn.addEventListener('click', saveNetworkPolicy);
    els.refreshLogBtn.addEventListener('click', loadNetworkModal);
    $('refreshTerminalBtn').addEventListener('click', refreshTerminalModal);
    els.terminalModal.addEventListener('click', (event) => {
      const btn = event.target.closest('[data-key]');
      if (btn) sendKeys(btn.getAttribute('data-key'));
    });

    els.settingsForm.addEventListener('submit', submitSettings);
    els.settingsNetworkPolicy.addEventListener('change', updateSettingsNetworkFields);
    els.settingsSkillUpload.addEventListener('change', () => {
      if (els.settingsSkillUpload.files && els.settingsSkillUpload.files.length) {
        uploadSettingsSkill(els.settingsSkillUpload.files[0]);
      }
    });
    els.settingsSkillsList.addEventListener('click', (event) => {
      const btn = event.target.closest('[data-skill-delete]');
      if (btn) deleteSettingsSkill(btn.getAttribute('data-skill-delete'));
    });
  }

  async function init() {
    bindEvents();
    await Promise.all([fetchState(), fetchModels(), fetchSkills(), fetchSettings(), fetchTemplates()]);
    connectEvents();
    // Periodically refresh state in case SSE is delayed; cheap and keeps UI honest.
    setInterval(() => {
      if (!state.connected) fetchState();
    }, 2000);
    setInterval(() => {
      const chat = selectedChat();
      if (!chat) return;
      if (isTeamView(chat)) {
        refreshTeamMessages(chat);
      } else if (chat.message_revision !== currentMessagesRevision) {
        loadMessages(chat.id, { preserveScroll: true });
      }
    }, 1500);
  }

  init();
})();
