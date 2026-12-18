(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const els = {
    sidebar: $('sidebar'),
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
  let teamHiddenByTeam = {};
  try {
    teamHiddenByTeam = JSON.parse(localStorage.getItem('herdr-chat-team-hidden') || '{}') || {};
  } catch {
    teamHiddenByTeam = {};
  }
  let teamAgentRowSeq = 0;
  let availableSkills = [];
  let sessionSkills = [];
  let skillsLoaded = false;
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

  function renderInline(raw) {
    const codeSpans = [];
    let text = String(raw ?? '').replace(/`([^`\n]+)`/g, (_, code) => {
      codeSpans.push(code);
      return `\u0000CODE${codeSpans.length - 1}\u0000`;
    });
    text = escapeHtml(text);
    text = text.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
    text = text.replace(/(^|\s)(https?:\/\/[^\s<]+)/g, (m, pre, url) => {
      const clean = url.replace(/[),.;]+$/, '');
      const trail = url.slice(clean.length);
      return `${pre}<a href="${clean}" target="_blank" rel="noopener noreferrer">${clean}</a>${trail}`;
    });
    text = text.replace(/\u0000CODE(\d+)\u0000/g, (_, i) => `<code>${escapeHtml(codeSpans[Number(i)])}</code>`);
    return text;
  }

  function renderMarkdown(raw) {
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
        out += paragraphs.map((p) => `<p>${renderInline(p.trim()).replace(/\n/g, '<br>')}</p>`).join('');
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

  function renderSkillsPicker(el, opts = {}) {
    const allSelected = opts.allSelected !== false;
    const skills = pickerSkills();
    if (!skills.length) {
      el.innerHTML = `<span class="skill-empty">No skills found. Add a folder containing SKILL.md to ./skills on the host${skillsLoaded ? '' : ' (loading…)'}.</span>`;
      return;
    }
    const hadInputs = el.querySelector('input[type="checkbox"]') !== null;
    const previous = new Set(
      [...el.querySelectorAll('input[type="checkbox"]:checked')].map((cb) => cb.value),
    );
    const explicitSelection = Array.isArray(opts.selectedIds) ? new Set(opts.selectedIds) : null;
    const usePrevious = opts.preserveSelection && hadInputs;
    el.innerHTML = `
      <div class="skills-picker-head">
        <span class="muted">${skills.length} available</span>
        <span class="skills-picker-actions">
          <button type="button" class="btn ghost small" data-skills-all>All</button>
          <button type="button" class="btn ghost small" data-skills-none>None</button>
        </span>
      </div>
      <div class="skills-list">
        ${skills.map((skill) => {
          const checked = explicitSelection
            ? explicitSelection.has(skill.id)
            : (usePrevious ? previous.has(skill.id) : allSelected);
          const desc = skill.description || '';
          const sessionOnly = skill.saved === false;
          return `<label class="skill-option" title="${escapeHtml(desc)}">
            <input type="checkbox" value="${escapeHtml(skill.id)}" ${checked ? 'checked' : ''}>
            <span class="skill-option-text">
              <strong>${escapeHtml(skill.name || skill.id)} <span class="muted">· ${escapeHtml(skill.id)}</span>${sessionOnly ? '<span class="skill-option-tag">session only</span>' : ''}</strong>
              <small>${escapeHtml(desc)}</small>
            </span>
          </label>`;
        }).join('')}
      </div>`;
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
    return [...el.querySelectorAll('input[type="checkbox"]:checked')].map((cb) => cb.value);
  }

  function bindSkillPicker(el) {
    el.addEventListener('click', (event) => {
      if (event.target.closest('[data-skills-all]')) {
        el.querySelectorAll('input[type="checkbox"]').forEach((cb) => { cb.checked = true; });
      } else if (event.target.closest('[data-skills-none]')) {
        el.querySelectorAll('input[type="checkbox"]').forEach((cb) => { cb.checked = false; });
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
          <div class="bubble">${renderMarkdown(msg.text)}</div>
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
        if (msg.text) {
          parts.push(`<div class="msg-text">${renderMarkdown(msg.text)}</div>`);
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
        const preview = String(msg.text || '').split('\n')[0].slice(0, 100);
        chunks.push(`<div class="msg tool" data-msg-id="${escapeHtml(msg.id)}">
          <details class="tool-result ${errClass}" ${msg.is_error ? 'open' : ''}>
            <summary>${escapeHtml(title)} <span class="muted">· ${escapeHtml(preview)}${String(msg.text || '').length > preview.length ? '…' : ''}</span></summary>
            <pre>${escapeHtml(msg.text || '')}</pre>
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
        return am - bm;
      });
  }

  function isTeamView(chat) {
    return Boolean(chat?.team_id && teamMembersFor(chat).length > 1);
  }

  function teamHiddenSet(teamId) {
    const ids = Array.isArray(teamHiddenByTeam[teamId]) ? teamHiddenByTeam[teamId] : [];
    return new Set(ids);
  }

  function isTeamPaneHidden(teamId, chatId) {
    return teamHiddenSet(teamId).has(chatId);
  }

  function setTeamPaneHidden(teamId, chatId, hidden) {
    const hiddenSet = teamHiddenSet(teamId);
    if (hidden) hiddenSet.add(chatId);
    else hiddenSet.delete(chatId);
    teamHiddenByTeam[teamId] = [...hiddenSet];
    localStorage.setItem('herdr-chat-team-hidden', JSON.stringify(teamHiddenByTeam));
  }

  function renderTeamView(chat) {
    if (!isTeamView(chat)) {
      els.teamBar.innerHTML = '';
      els.teamPanes.innerHTML = '';
      return;
    }
    const members = teamMembersFor(chat);
    const hidden = teamHiddenSet(chat.team_id);
    els.teamBar.innerHTML = `
      <div class="team-bar-label">👥 <strong>${escapeHtml(chat.team_name || 'Team')}</strong> <span class="muted">· toggle panes</span></div>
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
      </div>`;
    const visible = members.filter((m) => !hidden.has(m.id));
    if (!visible.length) {
      els.teamPanes.innerHTML = '<div class="team-empty">All panes are hidden. Toggle a teammate above to show their pane.</div>';
      return;
    }
    els.teamPanes.innerHTML = visible.map((m) => {
      const isActive = m.id === chat.id;
      const isMaster = m.team_role === 'master';
      const messages = teamMessages.get(m.id) || [];
      const body = buildMessagesHtml(m, messages, { compact: true });
      const status = m.status_label || m.status || 'unknown';
      return `<section class="team-pane ${isActive ? 'active' : ''}" data-team-pane="${escapeHtml(m.id)}">
        <header class="team-pane-head">
          <div class="team-pane-title">
            <span class="avatar small">${escapeHtml(initials(m.title))}<span class="status-dot ${escapeHtml(m.status || 'unknown')}"></span></span>
            <span class="team-pane-name">${escapeHtml(m.title)}</span>
            <span class="role-badge ${isMaster ? 'master' : ''}">${isMaster ? 'MASTER' : 'member'}</span>
            ${m.skills?.length ? `<span class="skill-badge" title="Skills: ${escapeHtml(m.skills.join(', '))}">🧩 ${escapeHtml(m.skills.map(skillLabel).join(', '))}</span>` : ''}
            ${m.skills?.length ? `<span class="tool-policy-badge ${m.allow_skill_tools ? 'allowed' : ''}" title="Skill tool execution ${m.allow_skill_tools ? 'allowed' : 'blocked'} for this agent">🔧 ${m.allow_skill_tools ? 'tools allowed' : 'tools blocked'}</span>` : ''}
          </div>
          <div class="team-pane-meta">
            <span class="status-pill small ${escapeHtml(m.status || 'unknown')}">${escapeHtml(status)}</span>
            <span class="muted team-agent-name">${escapeHtml(m.agent_name || '')}</span>
          </div>
        </header>
        <div class="team-pane-body">${body || `<div class="team-pane-empty">${m.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet.'}</div>`}</div>
        <footer class="team-pane-foot">${isActive ? 'Selected · composer below targets this agent' : 'Click to select this agent'}</footer>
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

  // ---------- Sending / actions ----------
  async function sendMessage(text) {
    const chat = selectedChat();
    if (!chat) return;
    const body = String(text ?? '').trim();
    if (!body) return;
    if (!state.connected) {
      toast('Herdr is not connected', 'error');
      return;
    }
    els.sendBtn.disabled = true;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}/messages`, {
        method: 'POST',
        body: { text: body },
      });
      els.messageInput.value = '';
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
    [els.usageModal, els.newTeamModal, els.newChatModal, els.networkModal, els.terminalModal, els.renameModal].forEach(closeModal);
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
    els.ncWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ncCwd.value = firstExisting?.cwd || '/workspace';
    els.ncProvider.value = modelsInfo.default_provider || '';
    els.ncModel.value = modelsInfo.default_model || '';
    els.ncNetworkPolicy.value = 'allowlist';
    els.ncAllow.value = '';
    els.ncAllowWrap.classList.remove('hidden');
    els.ncWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ncWorkspaceLabel.value = '';
    populateModelInputs();
    sessionSkills = [];
    if (els.ncSkillUploadStatus) els.ncSkillUploadStatus.textContent = '';
    renderSkillsPicker(els.ncSkills, { allSelected: true });
    fetchSkills().then(() => {
      if (!els.newChatModal.classList.contains('hidden')) {
        renderSkillsPicker(els.ncSkills, { allSelected: true, preserveSelection: true });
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
    els.ntWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ntCwd.value = firstExisting?.cwd || '/workspace';
    els.ntProvider.value = modelsInfo.default_provider || '';
    els.ntModel.value = modelsInfo.default_model || '';
    els.ntNetworkPolicy.value = 'allowlist';
    els.ntAllow.value = '';
    els.ntAllowWrap.classList.remove('hidden');
    els.ntWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ntWorkspaceLabel.value = '';
    sessionSkills = [];
    if (els.ntSkillUploadStatus) els.ntSkillUploadStatus.textContent = '';
    renderSkillsPicker(els.ntSkills, { allSelected: true });
    fetchSkills().then(() => {
      if (!els.newTeamModal.classList.contains('hidden')) {
        renderSkillsPicker(els.ntSkills, { allSelected: true, preserveSelection: true });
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
    populateModelInputs();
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

  // ---------- Event wiring ----------
  function bindEvents() {
    $('newChatBtn').addEventListener('click', openNewChatModal);
    $('emptyNewChatBtn').addEventListener('click', openNewChatModal);
    els.ncSkillUpload.addEventListener('change', () => {
      if (els.ncSkillUpload.files && els.ncSkillUpload.files.length) uploadSkillArchive('nc');
    });
    els.ntSkillUpload.addEventListener('change', () => {
      if (els.ntSkillUpload.files && els.ntSkillUpload.files.length) uploadSkillArchive('nt');
    });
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
          || !els.renameModal.classList.contains('hidden')) {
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
      const btn = event.target.closest('[data-team-toggle]');
      if (!btn) return;
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const id = btn.getAttribute('data-team-toggle');
      setTeamPaneHidden(chat.team_id, id, !isTeamPaneHidden(chat.team_id, id));
      renderTeamView(chat);
    });
    els.teamPanes.addEventListener('click', (event) => {
      if (event.target.closest('a')) return;
      const pane = event.target.closest('[data-team-pane]');
      if (!pane) return;
      const id = pane.getAttribute('data-team-pane');
      if (id && id !== selectedId) selectChat(id);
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
  }

  async function init() {
    bindEvents();
    await Promise.all([fetchState(), fetchModels(), fetchSkills()]);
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
