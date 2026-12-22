(() => {
  'use strict';

  // Migrate browser preferences saved under the previous app name.
  try {
    const legacyKeys = {
      'herdr-chat-selected': 'stormo-selected',
      'herdr-chat-collapsed': 'stormo-collapsed',
      'herdr-chat-collapsed-teams': 'stormo-collapsed-teams',
      'herdr-chat-team-layout': 'stormo-team-layout',
      'herdr-chat-team-hidden': 'stormo-team-hidden',
      'herdr-chat-archived-open': 'stormo-archived-open',
      'herdr-chat-render-modes': 'stormo-render-modes',
    };
    for (const [oldKey, newKey] of Object.entries(legacyKeys)) {
      const value = localStorage.getItem(oldKey);
      if (value !== null) {
        if (localStorage.getItem(newKey) === null) localStorage.setItem(newKey, value);
        localStorage.removeItem(oldKey);
      }
    }
    // Drop the old robot-avatar cache so bird avatars regenerate.
    localStorage.removeItem('herdr-chat-avatar-cache-v1');
  } catch {
    // localStorage may be unavailable.
  }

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
    renderModeBtn: $('renderModeBtn'),
    chatTitle: $('chatTitle'),
    statusPill: $('statusPill'),
    chatMeta: $('chatMeta'),
    chatBanner: $('chatBanner'),
    messages: $('messages'),
    messagesWrap: $('messagesWrap'),
    goToBottomBtn: $('goToBottomBtn'),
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
    birdsView: $('birdsView'),
    customGridModal: $('customGridModal'),
    cgCols: $('cgCols'),
    cgRows: $('cgRows'),
    cgPalette: $('cgPalette'),
    cgBoard: $('cgBoard'),
    cgStatus: $('cgStatus'),
    cgAuto: $('cgAuto'),
    cgClear: $('cgClear'),
    cgSave: $('cgSave'),
    newTeamModal: $('newTeamModal'),
    newTeamTitle: $('newTeamTitle'),
    newTeamForm: $('newTeamForm'),
    ntWizard: $('ntWizard'),
    ntWizardTask: $('ntWizardTask'),
    ntWizardMaxAgents: $('ntWizardMaxAgents'),
    ntWizardPlan: $('ntWizardPlan'),
    ntWizardClear: $('ntWizardClear'),
    ntWizardStatus: $('ntWizardStatus'),
    ntWizardError: $('ntWizardError'),
    ntTemplateSelect: $('ntTemplateSelect'),
    ntTemplateLoad: $('ntTemplateLoad'),
    ntTemplateSave: $('ntTemplateSave'),
    ntTemplateDelete: $('ntTemplateDelete'),
    ntName: $('ntName'),
    ntWorkspace: $('ntWorkspace'),
    ntWorkspaceLabel: $('ntWorkspaceLabel'),
    ntWorkspaceLabelWrap: $('ntWorkspaceLabelWrap'),
    ntCwd: $('ntCwd'),
    ntCwdGenerate: $('ntCwdGenerate'),
    ntProvider: $('ntProvider'),
    ntModel: $('ntModel'),
    ntNetworkPolicy: $('ntNetworkPolicy'),
    ntAllowWrap: $('ntAllowWrap'),
    ntAllow: $('ntAllow'),
    ntSkills: $('ntSkills'),
    ntSkillUpload: $('ntSkillUpload'),
    ntSkillSave: $('ntSkillSave'),
    ntSkillUploadStatus: $('ntSkillUploadStatus'),
    ntEnableTeamManagement: $('ntEnableTeamManagement'),
    ntMaxSpawnedAgents: $('ntMaxSpawnedAgents'),
    ntMaxExecutionSecs: $('ntMaxExecutionSecs'),
    ntMaxInputTokens: $('ntMaxInputTokens'),
    ntMaxOutputTokens: $('ntMaxOutputTokens'),
    ntAddAgent: $('ntAddAgent'),
    ntAddCount: $('ntAddCount'),
    ntMemberCount: $('ntMemberCount'),
    teamAgentRows: $('teamAgentRows'),
    ntSubmit: $('ntSubmit'),
    newTeamError: $('newTeamError'),
    addTeamAgentModal: $('addTeamAgentModal'),
    addTeamAgentForm: $('addTeamAgentForm'),
    daTeamId: $('daTeamId'),
    daTeamInfo: $('daTeamInfo'),
    daTitle: $('daTitle'),
    daAgentName: $('daAgentName'),
    daSystemPrompt: $('daSystemPrompt'),
    daProvider: $('daProvider'),
    daModel: $('daModel'),
    daSkills: $('daSkills'),
    daSubmit: $('daSubmit'),
    addTeamAgentError: $('addTeamAgentError'),
    newChatModal: $('newChatModal'),
    newChatTitle: $('newChatTitle'),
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
    ncCwdGenerate: $('ncCwdGenerate'),
    ncProvider: $('ncProvider'),
    ncModel: $('ncModel'),
    ncNetworkPolicy: $('ncNetworkPolicy'),
    ncAllowWrap: $('ncAllowWrap'),
    ncAllow: $('ncAllow'),
    ncSkills: $('ncSkills'),
    ncSkillUpload: $('ncSkillUpload'),
    ncSkillSave: $('ncSkillSave'),
    ncSkillUploadStatus: $('ncSkillUploadStatus'),
    ncMaxExecutionSecs: $('ncMaxExecutionSecs'),
    ncMaxInputTokens: $('ncMaxInputTokens'),
    ncMaxOutputTokens: $('ncMaxOutputTokens'),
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
    filesDrawer: $('filesDrawer'),
    filesBtn: $('filesBtn'),
    filesRoot: $('filesRoot'),
    filesBreadcrumb: $('filesBreadcrumb'),
    filesError: $('filesError'),
    filesList: $('filesList'),
    filesFoot: $('filesFoot'),
    filesRefreshBtn: $('filesRefreshBtn'),
    filesArchiveBtn: $('filesArchiveBtn'),
    filesCloseBtn: $('filesCloseBtn'),
    filePreviewModal: $('filePreviewModal'),
    filePreviewTitle: $('filePreviewTitle'),
    filePreviewBody: $('filePreviewBody'),
    filePreviewError: $('filePreviewError'),
    filePreviewOpenLink: $('filePreviewOpenLink'),
    filePreviewDownloadLink: $('filePreviewDownloadLink'),
    renameModal: $('renameModal'),
    renameForm: $('renameForm'),
    renameInput: $('renameInput'),
    workspaceMenu: $('workspaceMenu'),
    chatMenu: $('chatMenu'),
    usageModal: $('usageModal'),
    usageTitle: $('usageTitle'),
    usageRange: $('usageRange'),
    usageBackBtn: $('usageBackBtn'),
    usageRefreshBtn: $('usageRefreshBtn'),
    usageExportCsv: $('usageExportCsv'),
    usageExportJson: $('usageExportJson'),
    usageError: $('usageError'),
    usageTotals: $('usageTotals'),
    usagePlot: $('usagePlot'),
    usagePlotMeta: $('usagePlotMeta'),
    usageLegend: $('usageLegend'),
    usageTeamsSection: $('usageTeamsSection'),
    usageTeamsBody: $('usageTeamsBody'),
    usageAgentsTitle: $('usageAgentsTitle'),
    usageAgentsHint: $('usageAgentsHint'),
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
    settingsAddProvider: $('settingsAddProvider'),
    settingsProvidersList: $('settingsProvidersList'),
    settingsSkillsList: $('settingsSkillsList'),
    settingsSkillUpload: $('settingsSkillUpload'),
    settingsSkillStatus: $('settingsSkillStatus'),
    settingsError: $('settingsError'),
    toasts: $('toasts'),
  };

  let state = {
    connected: false,
    error: null,
    roost_version: null,
    workspaces: [],
    chats: [],
    network_backend: 'egress-proxy',
  };
  let modelsInfo = { default_provider: '', default_model: '', providers: [] };
  let selectedId = localStorage.getItem('stormo-selected') || null;
  let selectedMessages = [];
  const messageHistoryNav = { chatId: null, index: -1, draft: '' };
  const SCROLL_BOTTOM_THRESHOLD = 24;
  let messagesFollowing = true;
  let lastFetchedRevision = {};
  let currentMessagesRevision = null;
  let soloLoadSeq = 0;
  let terminalTimer = null;
  let blockedTerminalFetchedFor = null;
  let searchQuery = '';
  let lastSidebarSignature = null;
  const collapsedWorkspaces = new Set(JSON.parse(localStorage.getItem('stormo-collapsed') || '[]'));
  const collapsedTeams = new Set(JSON.parse(localStorage.getItem('stormo-collapsed-teams') || '[]'));
  let networkModalChatId = null;
  let terminalModalChatId = null;
  const teamMessages = new Map();
  const teamPaneScrollState = new Map();
  const teamScrollerScrollState = new Map();
  const teamRevisions = new Map();
  const teamLoading = new Set();
  let teamLayoutByTeam = {};
  try {
    teamLayoutByTeam = JSON.parse(localStorage.getItem('stormo-team-layout') || '{}') || {};
  } catch {
    teamLayoutByTeam = {};
  }
  try {
    const legacyHidden = JSON.parse(localStorage.getItem('stormo-team-hidden') || '{}') || {};
    for (const [teamId, ids] of Object.entries(legacyHidden)) {
      if (!teamLayoutByTeam[teamId] && Array.isArray(ids)) {
        teamLayoutByTeam[teamId] = { order: [], hidden: ids, maximized: null, arrangement: 'grid' };
      }
    }
  } catch {
    // Ignore malformed legacy layout.
  }
  let teamAgentRowSeq = 0;
  let lastTeamProposalName = '';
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
  const modelPickerStates = new WeakMap();
  let openModelPickerRoot = null;
  const ALLOWED_IMAGE_MIMES = new Set(['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'image/bmp', 'image/avif']);
  const MAX_PENDING_IMAGES = 8;
  const MAX_IMAGE_FILE_BYTES = 10 * 1024 * 1024;
  const MAX_TEAM_MEMBERS = 16;
  const TEAM_ARRANGEMENTS = ['grid', 'lead-left', 'lead-top', 'stack', 'custom'];
  const CUSTOM_GRID_GAP = 12;
  const birdsStateByTeam = new Map();
  let customGridDraft = null;
  let customGridPainting = null;
  let layoutResizeActive = false;
  const TEAM_MANAGEMENT_SKILL_ID = 'team-management';
  const DEFAULT_MEMBER_PROMPT = 'You are a team member. Work on the tasks assigned by the master, report concrete results and blockers using team_message, and ask when unsure.';
  let archivedExpanded = localStorage.getItem('stormo-archived-open') === '1';
  const CHAT_RENDER_MODES_KEY = 'stormo-render-modes';
  let chatRenderModes = {};
  try {
    const storedModes = JSON.parse(localStorage.getItem(CHAT_RENDER_MODES_KEY) || '{}');
    if (storedModes && typeof storedModes === 'object' && !Array.isArray(storedModes)) chatRenderModes = storedModes;
  } catch {
    chatRenderModes = {};
  }
  let contextMenuWorkspaceId = null;
  let contextMenuChatTarget = null;
  let contextMenuChatWorkspaceId = null;
  let chatModalEditingId = null;
  let teamModalMode = 'create';
  let teamModalEditingId = null;
  let usageTarget = null; // { workspaceId, scope: 'workspace'|'team'|'agent', id }
  let usageData = null;
  let usageRequestSeq = 0;
  let filesChatId = null;
  let filesPath = '';
  let filesData = null;
  let filesLoadSeq = 0;
  let filePreviewSeq = 0;
  const avatarMemCache = new Map();
  let avatarDiskCache = null;

  // ---------- Utilities ----------
  function escapeHtml(value) {
    return String(value ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function decodeHtmlEntities(value) {
    return String(value ?? '')
      .replace(/&quot;/gi, '"')
      .replace(/&#0*39;|&#x0*27;|&apos;/gi, "'")
      .replace(/&lt;/gi, '<')
      .replace(/&gt;/gi, '>')
      .replace(/&amp;/gi, '&');
  }

  function splitLocalUrl(raw) {
    const value = String(raw || '').trim();
    const hashIdx = value.indexOf('#');
    const withoutHash = hashIdx >= 0 ? value.slice(0, hashIdx) : value;
    const fragment = hashIdx >= 0 ? value.slice(hashIdx) : '';
    const queryIdx = withoutHash.indexOf('?');
    return {
      path: queryIdx >= 0 ? withoutHash.slice(0, queryIdx) : withoutHash,
      suffix: fragment,
    };
  }

  function decodeUrlPath(path) {
    try {
      return decodeURIComponent(path);
    } catch {
      return path;
    }
  }

  function normalizeWorkspacePath(path) {
    const parts = [];
    for (const part of String(path || '').split('/')) {
      if (!part || part === '.') continue;
      if (part === '..') {
        if (!parts.length) return '';
        parts.pop();
        continue;
      }
      parts.push(part);
    }
    return parts.join('/');
  }

  function makeRenderContext(chatId, options = {}) {
    const filePath = String(options.filePath || '');
    const dirParts = filePath.split('/').filter(Boolean);
    dirParts.pop();
    return {
      chatId: chatId || '',
      filePath,
      baseDir: dirParts.join('/'),
      refs: options.refs || new Map(),
    };
  }

  function resolveImageSrc(rawSrc, ctx) {
    const src = String(rawSrc || '').trim();
    if (!src) return '';
    if (/^(https?:\/\/|data:image\/|\/api\/)/i.test(src)) return src;
    const chatId = ctx?.chatId || '';
    if (!chatId) return '';
    if (src.startsWith('/workspace/')) {
      return `/api/chats/${encodeURIComponent(chatId)}/workspace-image?path=${encodeURIComponent(src)}`;
    }
    if (ctx?.filePath) {
      const local = splitLocalUrl(src);
      const rawPath = decodeUrlPath(local.path);
      if (!rawPath) return '';
      const rel = rawPath.startsWith('/')
        ? normalizeWorkspacePath(rawPath.slice(1))
        : normalizeWorkspacePath(ctx.baseDir ? `${ctx.baseDir}/${rawPath}` : rawPath);
      if (!rel) return '';
      return `/api/chats/${encodeURIComponent(chatId)}/files/content?path=${encodeURIComponent(rel)}`;
    }
    if (!src.startsWith('/') && /\.(png|jpe?g|gif|webp|bmp|avif)(?:[?#].*)?$/i.test(src)) {
      const local = splitLocalUrl(src);
      const rel = decodeUrlPath(local.path).replace(/^\.\//, '').replace(/^workspace\//, '');
      const full = `/workspace/${normalizeWorkspacePath(rel)}`;
      return `/api/chats/${encodeURIComponent(chatId)}/workspace-image?path=${encodeURIComponent(full)}`;
    }
    return '';
  }

  function resolveLinkUrl(raw, ctx) {
    const url = String(raw || '').trim().replace(/^<|>$/g, '');
    if (!url) return '';
    if (/^\s*(?:javascript|vbscript|data):/i.test(url)) return '';
    if (/^(?:https?:|mailto:|tel:|#)/i.test(url)) return url;
    if (/^\/api\//i.test(url)) return url;
    if (ctx?.filePath && ctx.chatId) {
      if (url.startsWith('//')) return '';
      const local = splitLocalUrl(url);
      const rawPath = decodeUrlPath(local.path);
      if (!rawPath) return '';
      let rel;
      if (rawPath.startsWith('/workspace/')) {
        rel = normalizeWorkspacePath(rawPath.slice('/workspace/'.length));
      } else if (rawPath.startsWith('/')) {
        rel = normalizeWorkspacePath(rawPath.slice(1));
      } else {
        rel = normalizeWorkspacePath(ctx.baseDir ? `${ctx.baseDir}/${rawPath}` : rawPath);
      }
      if (!rel) return '';
      return `/api/chats/${encodeURIComponent(ctx.chatId)}/files/content?path=${encodeURIComponent(rel)}${local.suffix || ''}`;
    }
    if (url.startsWith('/') && !url.startsWith('//')) return url;
    if (url.startsWith('./') || url.startsWith('../')) return url;
    return '';
  }

  function normalizeRefKey(label) {
    return String(label || '').trim().toLowerCase().replace(/\s+/g, ' ');
  }

  function extractReferenceDefinitions(lines) {
    const refs = new Map();
    const remaining = [];
    let fenceChar = '';
    let fenceLen = 0;
    for (const line of lines) {
      if (fenceChar) {
        remaining.push(line);
        const close = line.match(/^\s{0,3}(`{3,}|~{3,})\s*$/);
        if (close && close[1][0] === fenceChar && close[1].length >= fenceLen) {
          fenceChar = '';
          fenceLen = 0;
        }
        continue;
      }
      const fence = line.match(/^\s{0,3}(`{3,}|~{3,})/);
      if (fence) {
        fenceChar = fence[1][0];
        fenceLen = fence[1].length;
        remaining.push(line);
        continue;
      }
      const match = line.match(/^\s{0,3}\[([^\]]+)\]:\s*(?:<([^>\n]+)>|(\S+))(?:\s+(?:"([^"]*)"|'([^']*)'|\(([^)]*)\)))?\s*$/);
      if (match) {
        const key = normalizeRefKey(match[1]);
        if (key && !refs.has(key)) {
          refs.set(key, {
            url: decodeHtmlEntities(match[2] || match[3] || ''),
            title: decodeHtmlEntities(match[4] ?? match[5] ?? match[6] ?? ''),
          });
          remaining.push('');
          continue;
        }
      }
      remaining.push(line);
    }
    return { refs, lines: remaining };
  }

  function parseHtmlAttributes(raw) {
    const attrs = {};
    const re = /([a-zA-Z_:][-a-zA-Z0-9_:.]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))/g;
    let match;
    while ((match = re.exec(raw))) {
      const name = match[1].toLowerCase();
      const value = match[2] !== undefined ? match[2] : match[3] !== undefined ? match[3] : match[4];
      attrs[name] = decodeHtmlEntities(value);
    }
    return attrs;
  }

  function sanitizeDimension(value) {
    const trimmed = String(value || '').trim();
    return /^\d{1,4}(?:\.\d+)?(?:px|%)?$/.test(trimmed) ? trimmed : '';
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

  function renderInline(raw, ctx) {
    const tokens = [];
    const protect = (html) => {
      const index = tokens.length;
      tokens.push(html);
      return `\u0000T${index}\u0000`;
    };
    const chatId = ctx?.chatId || '';
    const refs = ctx?.refs || new Map();
    const lookupRef = (label) => {
      const key = normalizeRefKey(label);
      return key && refs.has(key) ? refs.get(key) : null;
    };
    const renderRefImage = (alt, label) => {
      const def = lookupRef(label);
      if (!def) return '';
      const resolved = resolveImageSrc(def.url, ctx);
      if (!resolved) return '';
      return renderMarkdownImage(resolved, alt || '', def.title);
    };
    let text = String(raw ?? '');
    // Backslash escapes.
    text = text.replace(/\\([\\`*_{}\[\]()#+\-.!|~>])/g, (_, ch) => protect(escapeHtml(ch)));
    // Inline code spans.
    text = text.replace(/`([^`\n]+)`/g, (_, code) => protect(`<code>${escapeHtml(code)}</code>`));
    // Raw HTML images (GitHub-style markdown allows simple inline HTML).
    text = text.replace(/<img\b(?:"[^"]*"|'[^']*'|[^'">])*>/gi, (match) => {
      const attrs = parseHtmlAttributes(match.replace(/^<img\b/i, '').replace(/\/?>\s*$/, ''));
      if (!attrs.src) return match;
      const resolved = resolveImageSrc(attrs.src, ctx);
      if (!resolved) return match;
      return protect(renderMarkdownImage(resolved, attrs.alt || '', attrs.title || '', {
        width: attrs.width,
        height: attrs.height,
      }));
    });
    text = text.replace(/<br\s*\/?>/gi, () => protect('<br>'));
    // Reference-style images.
    text = text.replace(/!\[([^\]]*)\]\[([^\]]*)\]/g, (match, alt, label) => {
      const html = renderRefImage(alt, label || alt);
      return html ? protect(html) : match;
    });
    text = text.replace(/!\[([^\]]*)\](?![\[(])/g, (match, alt) => {
      const html = renderRefImage(alt, alt);
      return html ? protect(html) : match;
    });
    // Inline images before links so ![alt](url) isn't parsed as a link.
    text = text.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+["']([^"']*)["'])?\)/g, (match, alt, src, title) => {
      const resolved = resolveImageSrc(src, ctx);
      if (!resolved) return match;
      return protect(renderMarkdownImage(resolved, alt, title));
    });
    // Reference-style links.
    text = text.replace(/(!?)\[([^\]]+)\]\[([^\]]*)\]/g, (match, bang, label, ref) => {
      if (bang) return match;
      const def = lookupRef(ref || label);
      if (!def) return match;
      const safe = resolveLinkUrl(def.url, ctx);
      if (!safe) return match;
      const titleAttr = def.title ? ` title="${escapeHtml(def.title)}"` : '';
      return protect(`<a href="${escapeHtml(safe)}" target="_blank" rel="noopener noreferrer"${titleAttr}>${formatInlineFragment(label)}</a>`);
    });
    // Inline links.
    text = text.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+["']([^"']*)["'])?\)/g, (match, label, href, title) => {
      const safe = resolveLinkUrl(href, ctx);
      if (!safe) return match;
      const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
      return protect(`<a href="${escapeHtml(safe)}" target="_blank" rel="noopener noreferrer"${titleAttr}>${formatInlineFragment(label)}</a>`);
    });
    // Shortcut reference links.
    text = text.replace(/(!?)\[([^\]]+)\](?![\[(])/g, (match, bang, label) => {
      if (bang) return match;
      const def = lookupRef(label);
      if (!def) return match;
      const safe = resolveLinkUrl(def.url, ctx);
      if (!safe) return match;
      const titleAttr = def.title ? ` title="${escapeHtml(def.title)}"` : '';
      return protect(`<a href="${escapeHtml(safe)}" target="_blank" rel="noopener noreferrer"${titleAttr}>${formatInlineFragment(label)}</a>`);
    });
    // Angle-bracket autolinks.
    text = text.replace(/<((?:https?:\/\/|mailto:)[^>\s]+)>/gi, (match, url) => {
      const safe = resolveLinkUrl(url, ctx);
      if (!safe) return match;
      return protect(`<a href="${escapeHtml(safe)}" target="_blank" rel="noopener noreferrer">${escapeHtml(url)}</a>`);
    });
    text = escapeHtml(text);
    text = applyInlineFormatting(text);
    text = linkifyBareUrls(text);
    // Restore protected tokens. Link labels can themselves contain nested tokens.
    for (let pass = 0; pass < 5 && /\u0000T\d+\u0000/.test(text); pass += 1) {
      text = text.replace(/\u0000T(\d+)\u0000/g, (match, index) => {
        const value = tokens[Number(index)];
        return value === undefined ? match : value;
      });
    }
    return text;
  }

  function renderMarkdownImage(src, alt, title, extra = {}) {
    const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
    const width = sanitizeDimension(extra.width);
    const height = sanitizeDimension(extra.height);
    const widthAttr = width ? ` width="${escapeHtml(width)}"` : '';
    const heightAttr = height ? ` height="${escapeHtml(height)}"` : '';
    return `<a class="msg-image-link" href="${escapeHtml(src)}" target="_blank" rel="noopener"><img class="md-image" src="${escapeHtml(src)}" alt="${escapeHtml(alt || '')}"${titleAttr}${widthAttr}${heightAttr} loading="lazy"></a>`;
  }

  function applyInlineFormatting(text) {
    text = text.replace(/\*\*\*([^*\n]+)\*\*\*/g, '<strong><em>$1</em></strong>');
    text = text.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
    text = text.replace(/__([^_\n]+)__/g, '<strong>$1</strong>');
    text = text.replace(/(^|[^A-Za-z0-9_])_([^_\n]+)_(?=[^A-Za-z0-9_]|$)/g, '$1<em>$2</em>');
    text = text.replace(/\*([^*\n]+)\*/g, '<em>$1</em>');
    text = text.replace(/~~([^~\n]+)~~/g, '<del>$1</del>');
    return text;
  }

  function formatInlineFragment(raw) {
    return applyInlineFormatting(escapeHtml(String(raw ?? '')));
  }

  function linkifyBareUrls(text) {
    return text.replace(/(^|[\s(])((?:https?:\/\/|www\.)[^\s<]+)/g, (match, prefix, rawUrl) => {
      let url = rawUrl;
      let trail = '';
      while (url.length && /[.,;:!?]$/.test(url)) {
        trail = url.slice(-1) + trail;
        url = url.slice(0, -1);
      }
      while (url.endsWith(')') && (url.match(/\(/g) || []).length < (url.match(/\)/g) || []).length) {
        trail = ')' + trail;
        url = url.slice(0, -1);
      }
      if (!url) return match;
      const href = /^www\./i.test(url) ? `https://${url}` : url;
      return `${prefix}<a href="${href}" target="_blank" rel="noopener noreferrer">${url}</a>${trail}`;
    });
  }

  function leadingIndent(line) {
    let count = 0;
    for (const ch of String(line)) {
      if (ch === ' ') count += 1;
      else if (ch === '\t') count += 4;
      else break;
    }
    return count;
  }

  function matchListItem(line) {
    const match = String(line).match(/^(\s*)([-+*]|\d+[.)])\s+(.*)$/);
    if (!match) return null;
    return {
      indent: match[1].replace(/\t/g, '    ').length,
      ordered: /\d/.test(match[2]),
      text: match[3],
    };
  }

  function splitTableRow(line) {
    let s = String(line).trim();
    if (s.startsWith('|')) s = s.slice(1);
    if (s.endsWith('|')) s = s.slice(0, -1);
    const cells = [];
    let current = '';
    for (let i = 0; i < s.length; i += 1) {
      const ch = s[i];
      if (ch === '\\' && s[i + 1] === '|') {
        current += '|';
        i += 1;
        continue;
      }
      if (ch === '|') {
        cells.push(current.trim());
        current = '';
        continue;
      }
      current += ch;
    }
    cells.push(current.trim());
    return cells;
  }

  function isTableSeparator(line) {
    if (!line || !line.includes('-')) return false;
    const cells = splitTableRow(line);
    return cells.length > 0 && cells.every((cell) => /^:?-{3,}:?$/.test(cell));
  }

  function consumeList(lines, start, ctx) {
    const first = matchListItem(lines[start]);
    const baseIndent = first.indent;
    const ordered = first.ordered;
    let html = ordered ? '<ol>' : '<ul>';
    let i = start;
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) break;
      const item = matchListItem(line);
      if (!item) break;
      if (item.indent !== baseIndent || item.ordered !== ordered) break;
      let text = item.text;
      i += 1;
      let nested = '';
      while (i < lines.length) {
        const nextLine = lines[i];
        if (!nextLine.trim()) break;
        const nextItem = matchListItem(nextLine);
        if (nextItem) {
          if (nextItem.indent > baseIndent) {
            const child = consumeList(lines, i, ctx);
            nested += child.html;
            i = child.next;
            continue;
          }
          break;
        }
        if (leadingIndent(nextLine) > baseIndent) {
          text += '\n' + nextLine.trim();
          i += 1;
          continue;
        }
        break;
      }
      let prefix = '';
      const task = text.match(/^\[([ xX])\]\s+(.*)$/s);
      if (task) {
        const checked = task[1].toLowerCase() === 'x' ? ' checked' : '';
        prefix = `<input type="checkbox" class="md-task-checkbox" disabled${checked}> `;
        text = task[2];
      }
      const rendered = renderInline(text, ctx).replace(/\n/g, '<br>');
      html += `<li>${prefix}${rendered}${nested}</li>`;
    }
    html += ordered ? '</ol>' : '</ul>';
    return { html, next: i };
  }

  function isMarkdownBlockStart(lines, index) {
    const line = lines[index];
    if (!line || !line.trim()) return true;
    if (/^\s{0,3}(`{3,}|~{3,})\s*/.test(line)) return true;
    if (/^\s{0,3}(#{1,6})\s+/.test(line)) return true;
    if (/^\s{0,3}(?:([-*_])(?:\s*\1){2,})\s*$/.test(line)) return true;
    if (/^\s{0,3}>\s?/.test(line)) return true;
    if (matchListItem(line)) return true;
    if (line.includes('|') && index + 1 < lines.length && isTableSeparator(lines[index + 1])) return true;
    return false;
  }

  function parseMarkdownBlocks(lines, ctx) {
    const out = [];
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) {
        i += 1;
        continue;
      }
      const fence = line.match(/^\s{0,3}(`{3,}|~{3,})\s*([^\s`]*)/);
      if (fence) {
        const marker = fence[1];
        const lang = fence[2] || '';
        const code = [];
        i += 1;
        const closeRe = new RegExp(`^\\s{0,3}${marker[0]}{${marker.length},}\\s*$`);
        while (i < lines.length && !closeRe.test(lines[i])) {
          code.push(lines[i]);
          i += 1;
        }
        if (i < lines.length) i += 1;
        const langClass = /^[a-zA-Z0-9_+-]+$/.test(lang) ? ` class="language-${escapeHtml(lang)}"` : '';
        out.push(`<pre><code${langClass}>${escapeHtml(code.join('\n'))}</code></pre>`);
        continue;
      }
      const heading = line.match(/^\s{0,3}(#{1,6})\s+(.*?)(?:\s+#+)?\s*$/);
      if (heading) {
        const level = heading[1].length;
        out.push(`<h${level}>${renderInline(heading[2], ctx)}</h${level}>`);
        i += 1;
        continue;
      }
      if (/^\s{0,3}(?:([-*_])(?:\s*\1){2,})\s*$/.test(line)) {
        out.push('<hr>');
        i += 1;
        continue;
      }
      if (i + 1 < lines.length && line.includes('|') && isTableSeparator(lines[i + 1])) {
        const header = splitTableRow(line);
        const aligns = splitTableRow(lines[i + 1]).map((cell) => {
          const trimmed = cell.trim();
          if (trimmed.startsWith(':') && trimmed.endsWith(':')) return 'center';
          if (trimmed.endsWith(':')) return 'right';
          return 'left';
        });
        i += 2;
        const rows = [];
        while (i < lines.length && lines[i].trim() && lines[i].includes('|')) {
          rows.push(splitTableRow(lines[i]));
          i += 1;
        }
        const cellHtml = (tag, content, index) => `<${tag} style="text-align:${aligns[index] || 'left'}">${renderInline(content, ctx)}</${tag}>`;
        const headHtml = `<tr>${header.map((cell, index) => cellHtml('th', cell, index)).join('')}</tr>`;
        const bodyHtml = rows.map((row) => `<tr>${header.map((_, index) => cellHtml('td', row[index] ?? '', index)).join('')}</tr>`).join('');
        out.push(`<div class="md-table-wrap"><table><thead>${headHtml}</thead>${bodyHtml ? `<tbody>${bodyHtml}</tbody>` : ''}</table></div>`);
        continue;
      }
      if (/^\s{0,3}>\s?/.test(line)) {
        const quote = [];
        while (i < lines.length && /^\s{0,3}>\s?/.test(lines[i])) {
          quote.push(lines[i].replace(/^\s{0,3}>\s?/, ''));
          i += 1;
        }
        out.push(`<blockquote>${parseMarkdownBlocks(quote, ctx)}</blockquote>`);
        continue;
      }
      if (matchListItem(line)) {
        const list = consumeList(lines, i, ctx);
        out.push(list.html);
        i = list.next;
        continue;
      }
      const paragraph = [line];
      i += 1;
      while (i < lines.length && lines[i].trim() && !isMarkdownBlockStart(lines, i)) {
        paragraph.push(lines[i]);
        i += 1;
      }
      out.push(`<p>${paragraph.map((p) => renderInline(p, ctx)).join('<br>')}</p>`);
    }
    return out.join('');
  }

  function renderMarkdown(raw, chatId, options = {}) {
    const text = String(raw ?? '').replace(/\r\n?/g, '\n');
    if (!text.trim()) return '';
    const { refs, lines } = extractReferenceDefinitions(text.split('\n'));
    const ctx = makeRenderContext(chatId, { ...options, refs });
    return parseMarkdownBlocks(lines, ctx);
  }

  function renderModeFor(chatId) {
    return chatRenderModes[chatId] === 'text' ? 'text' : 'markdown';
  }

  function setChatRenderMode(chatId, mode) {
    if (!chatId) return;
    if (mode === 'text') chatRenderModes[chatId] = 'text';
    else delete chatRenderModes[chatId];
    try {
      localStorage.setItem(CHAT_RENDER_MODES_KEY, JSON.stringify(chatRenderModes));
    } catch {
      // Ignore storage failures; the in-memory mode still applies.
    }
  }

  function toggleChatRenderMode(chatId) {
    if (!chatId) return;
    const next = renderModeFor(chatId) === 'text' ? 'markdown' : 'text';
    setChatRenderMode(chatId, next);
    const chat = selectedChat();
    if (!chat) return;
    renderMain();
    if (!isTeamView(chat)) renderMessages();
  }

  function renderChatText(raw, chatId, mode) {
    const text = String(raw ?? '');
    if (!text) return '';
    if (mode === 'text') return `<div class="msg-plain">${escapeHtml(text)}</div>`;
    return `<div class="md-body">${renderMarkdown(text, chatId)}</div>`;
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

  const copyTextCache = new Map();
  const COPY_ICON_SVG = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="12" height="12" rx="2"></rect><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path></svg>';
  const CHECK_ICON_SVG = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"></path></svg>';

  async function copyTextToClipboard(text) {
    const value = String(text ?? '');
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(value);
        return true;
      }
    } catch (err) {
      // Fall through to the legacy fallback below.
    }
    try {
      const ta = document.createElement('textarea');
      ta.value = value;
      ta.setAttribute('readonly', '');
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      ta.remove();
      return ok;
    } catch (err) {
      return false;
    }
  }

  function copyButtonHtml(msg, label) {
    const id = escapeHtml(msg.id);
    copyTextCache.set(String(msg.id), String(msg.text ?? ''));
    return `<button type="button" class="msg-copy-btn" data-copy-msg="${id}" title="${escapeHtml(label)}" aria-label="${escapeHtml(label)}">${COPY_ICON_SVG}</button>`;
  }

  async function handleCopyMessage(event) {
    const btn = event.target.closest('[data-copy-msg]');
    if (!btn) return false;
    const id = btn.getAttribute('data-copy-msg');
    const text = copyTextCache.get(String(id)) ?? '';
    const ok = await copyTextToClipboard(text);
    if (ok) {
      btn.classList.add('copied');
      btn.innerHTML = CHECK_ICON_SVG;
      clearTimeout(btn._copyResetTimer);
      btn._copyResetTimer = setTimeout(() => {
        btn.classList.remove('copied');
        btn.innerHTML = COPY_ICON_SVG;
      }, 1400);
    } else {
      toast('Could not copy to clipboard', 'error');
    }
    return true;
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

  function parseLimitValue(raw) {
    const value = String(raw ?? '').trim();
    if (!value) return null;
    const num = Number(value);
    if (!Number.isFinite(num) || num <= 0) return null;
    return Math.floor(num);
  }

  function collectLimits(prefix) {
    return {
      max_execution_secs: parseLimitValue(els[`${prefix}MaxExecutionSecs`]?.value),
      max_input_tokens: parseLimitValue(els[`${prefix}MaxInputTokens`]?.value),
      max_output_tokens: parseLimitValue(els[`${prefix}MaxOutputTokens`]?.value),
    };
  }

  function applyLimitsToForm(prefix, limits) {
    const data = limits && typeof limits === 'object' ? limits : {};
    const set = (suffix, value) => {
      const input = els[`${prefix}${suffix}`];
      if (input) input.value = value ? String(value) : '';
    };
    set('MaxExecutionSecs', data.max_execution_secs);
    set('MaxInputTokens', data.max_input_tokens);
    set('MaxOutputTokens', data.max_output_tokens);
  }

  function formatDuration(seconds) {
    const total = Math.max(0, Math.floor(Number(seconds) || 0));
    if (total >= 3600 && total % 3600 === 0) return `${total / 3600}h`;
    if (total >= 60 && total % 60 === 0) return `${total / 60}m`;
    return `${total}s`;
  }

  function limitsLabel(limits) {
    if (!limits || typeof limits !== 'object') return '';
    const parts = [];
    if (limits.max_execution_secs) parts.push(`⏱ ${formatDuration(limits.max_execution_secs)}`);
    if (limits.max_input_tokens) parts.push(`↑ ${Number(limits.max_input_tokens).toLocaleString()}`);
    if (limits.max_output_tokens) parts.push(`↓ ${Number(limits.max_output_tokens).toLocaleString()}`);
    return parts.length ? `Limits: ${parts.join(' · ')}` : '';
  }

  function limitHitText(hit) {
    if (!hit) return '';
    const limit = Number(hit.limit) || 0;
    const observed = Number(hit.observed) || 0;
    if (hit.kind === 'execution_time') {
      return `Agent stopped: max execution time reached (${formatDuration(observed)} of ${formatDuration(limit)}).`;
    }
    if (hit.kind === 'input_tokens') {
      return `Agent stopped: max input tokens reached (${observed.toLocaleString()} of ${limit.toLocaleString()}).`;
    }
    if (hit.kind === 'output_tokens') {
      return `Agent stopped: max output tokens reached (${observed.toLocaleString()} of ${limit.toLocaleString()}).`;
    }
    return 'Agent stopped: an execution limit was reached.';
  }

  function initials(title) {
    const clean = String(title || 'π').trim();
    if (!clean) return 'π';
    const words = clean.split(/\s+/).filter(Boolean);
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return (words[0][0] + words[1][0]).toUpperCase();
  }

  // ---------- Agent avatars ----------
  const AVATAR_CACHE_KEY = 'stormo-avatar-cache-v2';
  const AVATAR_CACHE_LIMIT = 300;

  function hashString(value) {
    const str = String(value ?? '');
    let h = 2166136261 >>> 0;
    for (let i = 0; i < str.length; i += 1) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619) >>> 0;
    }
    return h >>> 0;
  }

  function seededRandom(seed) {
    let a = hashString(seed) || 0x9e3779b9;
    return () => {
      a ^= a << 13; a >>>= 0;
      a ^= a >>> 17;
      a ^= a << 5; a >>>= 0;
      return a / 4294967296;
    };
  }

  function hslColor(h, s, l) {
    const hue = ((Number(h) % 360) + 360) % 360;
    return `hsl(${Math.round(hue)}, ${Math.round(s)}%, ${Math.round(l)}%)`;
  }

  function loadAvatarDiskCache() {
    if (avatarDiskCache) return avatarDiskCache;
    avatarDiskCache = {};
    try {
      const raw = localStorage.getItem(AVATAR_CACHE_KEY);
      const parsed = raw ? JSON.parse(raw) : {};
      if (parsed && typeof parsed === 'object') {
        for (const [key, value] of Object.entries(parsed)) {
          if (typeof value === 'string' && value.startsWith('<svg')) {
            avatarDiskCache[key] = value;
            if (avatarMemCache.size < AVATAR_CACHE_LIMIT) avatarMemCache.set(key, value);
          }
        }
      }
    } catch {
      avatarDiskCache = {};
    }
    return avatarDiskCache;
  }

  function persistAvatarCache() {
    if (!avatarDiskCache) return;
    try {
      const keys = Object.keys(avatarDiskCache);
      if (keys.length > AVATAR_CACHE_LIMIT) {
        for (const key of keys.slice(0, keys.length - AVATAR_CACHE_LIMIT)) {
          delete avatarDiskCache[key];
        }
      }
      localStorage.setItem(AVATAR_CACHE_KEY, JSON.stringify(avatarDiskCache));
    } catch {
      // localStorage may be unavailable or full; memory cache still works.
    }
  }

  function avatarSeedForChat(chat) {
    return String(chat?.agent_name || chat?.id || chat?.title || 'pi-agent');
  }

  function agentAvatarCacheKey(chat, master) {
    return `agent|${avatarSeedForChat(chat)}|${master ? 'lead' : 'member'}`;
  }

  function avatarSvgFromCache(key, generate) {
    const memory = avatarMemCache.get(key);
    if (memory) return memory;
    const disk = loadAvatarDiskCache();
    if (typeof disk[key] === 'string') {
      avatarMemCache.set(key, disk[key]);
      return disk[key];
    }
    const svg = generate();
    avatarMemCache.set(key, svg);
    disk[key] = svg;
    persistAvatarCache();
    return svg;
  }

  const BIRD_BREEDS = [
    { id: 'starling', body: '#46566b', shade: '#2c3949', belly: '#7f93a9', wing: '#263241', beak: '#f2c14e', beakType: 'short', eye: '#171c24', speckles: true },
    { id: 'owl', body: '#8b6b4b', shade: '#6c5137', belly: '#e5d1b4', wing: '#5f462f', beak: '#e8a23a', beakType: 'short', eye: '#f5b73b', bigEyes: true, tufts: true, faceDisc: '#ead9bd' },
    { id: 'robin', body: '#6c5b4b', shade: '#514235', belly: '#e77a3f', wing: '#4b3c30', beak: '#e5c04a', beakType: 'short', eye: '#161616', breastPatch: '#e77a3f' },
    { id: 'cardinal', body: '#ce3540', shade: '#a52630', belly: '#e45a61', wing: '#9a222b', beak: '#f0a33a', beakType: 'short', eye: '#17171b', crest: 'tall', faceMask: '#222227' },
    { id: 'bluejay', body: '#3f80d2', shade: '#2d5fa5', belly: '#eef3f9', wing: '#28508c', beak: '#2a2c33', beakType: 'short', eye: '#161616', crest: 'tuft', necklace: '#20242b' },
    { id: 'parrot', body: '#30ad6b', shade: '#228a53', belly: '#f2d56d', wing: '#1e7c4a', beak: '#f2a03a', beakType: 'hook', eye: '#141414', facePatch: '#f8f3e7', wingAccent: '#ef5f5f' },
    { id: 'penguin', body: '#252e3a', shade: '#161c25', belly: '#f4f7fb', wing: '#141a22', beak: '#f08a2c', beakType: 'short', eye: '#141414', facePatch: '#f4f7fb' },
    { id: 'seagull', body: '#f1f5f9', shade: '#cfd9e3', belly: '#ffffff', wing: '#9aa9b9', beak: '#f0b43a', beakType: 'short', eye: '#23272e' },
    { id: 'sparrow', body: '#9a7752', shade: '#7a5c3e', belly: '#e7d3b5', wing: '#6c5035', beak: '#d9a441', beakType: 'short', eye: '#171717', cheek: '#4a3321' },
    { id: 'canary', body: '#f1cf3e', shade: '#d1aa22', belly: '#faea93', wing: '#c1981c', beak: '#e88c38', beakType: 'short', eye: '#1b1b1b' },
    { id: 'crow', body: '#2a303c', shade: '#171b23', belly: '#394150', wing: '#141920', beak: '#3d434f', beakType: 'short', eye: '#f2f5fa' },
    { id: 'hummingbird', body: '#2f9e7c', shade: '#1f795d', belly: '#edf5f2', wing: '#1d6a52', beak: '#2b2f36', beakType: 'long', eye: '#141414', throat: '#e34f6c' },
    { id: 'eagle', body: '#71563b', shade: '#543d28', belly: '#f0e5d4', wing: '#493421', beak: '#f0b232', beakType: 'hook', eye: '#241a12', headWhite: '#f3ede2' },
    { id: 'cockatoo', body: '#f3f1ea', shade: '#d7d2c7', belly: '#ffffff', wing: '#cbc5b8', beak: '#3a3d44', beakType: 'hook', eye: '#1a1a1a', crest: 'cockatoo' },
  ];

  // Build one bird character (bust, no background) in the shared 64×64 space.
  function buildBirdFigure(seedKey, master) {
    const rand = seededRandom(seedKey);
    const hue = Math.floor(rand() * 360);
    const breed = BIRD_BREEDS[Math.floor(rand() * BIRD_BREEDS.length)];
    const accent = hslColor((hue + 165) % 360, 82, 66);
    const accentDeep = hslColor((hue + 165) % 360, 70, 48);
    const ink = '#1b2029';
    const white = '#f6fbff';
    const headColor = breed.headWhite || breed.body;
    const parts = [];

    // Shoulders / body.
    parts.push(`<path d="M9 64 C10 51 19 45 32 45 C45 45 54 51 55 64 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.4"/>`);
    if (breed.breastPatch) {
      parts.push(`<path d="M18 64 C18 52 24 46 32 46 C40 46 46 52 46 64 Z" fill="${breed.breastPatch}"/>`);
    }
    if (breed.belly) {
      parts.push(`<ellipse cx="32" cy="58" rx="${breed.id === 'penguin' ? 13.5 : 11.5}" ry="10" fill="${breed.belly}" opacity="0.96"/>`);
    }
    // Folded wings.
    parts.push(`<path d="M9 64 C11 52 17 47 24 46 C18.5 51 16.5 57 16.5 64 Z" fill="${breed.wing}" opacity="0.94"/>`);
    parts.push(`<path d="M55 64 C53 52 47 47 40 46 C45.5 51 47.5 57 47.5 64 Z" fill="${breed.wing}" opacity="0.94"/>`);
    if (breed.wingAccent) {
      parts.push(`<path d="M13 58 C15 52 18 49 21 47.5 L20 56 Z" fill="${breed.wingAccent}" opacity="0.9"/><path d="M51 58 C49 52 46 49 43 47.5 L44 56 Z" fill="${breed.wingAccent}" opacity="0.9"/>`);
    }
    // Starling speckles.
    if (breed.speckles) {
      for (let i = 0; i < 7; i += 1) {
        const sx = 21 + rand() * 22;
        const sy = 49 + rand() * 10;
        parts.push(`<circle cx="${sx.toFixed(1)}" cy="${sy.toFixed(1)}" r="${(0.7 + rand() * 0.7).toFixed(1)}" fill="${white}" opacity="0.35"/>`);
      }
    }
    if (breed.necklace) {
      parts.push(`<path d="M19 43 Q32 51 45 43" fill="none" stroke="${breed.necklace}" stroke-width="3.2" stroke-linecap="round" opacity="0.9"/>`);
    }

    // Neckwear goes under the head.
    const neckStyles = ['none', 'scarf', 'bowtie', 'tie', 'bandana', 'collar', 'necklace'];
    const neckStyle = master ? 'tie' : neckStyles[Math.floor(rand() * neckStyles.length)];
    if (neckStyle === 'scarf') {
      parts.push(`<path d="M17 41 Q32 50 47 41 L46 47 Q32 56 18 47 Z" fill="${accent}"/>`);
      parts.push(`<path d="M38 47 L43 48 L41 61 L35 60 Z" fill="${accentDeep}"/>`);
      parts.push(`<path d="M36 52 L42 53 M35 56 L41 57" stroke="${white}" stroke-width="1" opacity="0.5"/>`);
    } else if (neckStyle === 'bowtie') {
      parts.push(`<path d="M32 46 L21 41 L21 51 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.1" stroke-linejoin="round"/>`);
      parts.push(`<path d="M32 46 L43 41 L43 51 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.1" stroke-linejoin="round"/>`);
      parts.push(`<circle cx="32" cy="46" r="2.6" fill="${accentDeep}" stroke="${white}" stroke-width="0.8"/>`);
    } else if (neckStyle === 'tie') {
      parts.push(`<path d="M23 42 L32 49 L41 42 L38 41 L32 45 L26 41 Z" fill="${white}" opacity="0.96"/>`);
      parts.push(`<path d="M32 46 L28.4 48.5 L26.5 58 L32 62.5 L37.5 58 L35.6 48.5 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.2" stroke-linejoin="round"/>`);
      parts.push(`<path d="M28 51.5 L36 51.5 M27.6 55.5 L36.4 55.5" stroke="${accentDeep}" stroke-width="1.1" opacity="0.55"/>`);
      if (master) {
        parts.push(`<circle cx="32" cy="52" r="1.8" fill="${white}" opacity="0.9"/>`);
      }
    } else if (neckStyle === 'bandana') {
      parts.push(`<path d="M18 42 Q32 50 46 42 L40 52 L32 47 L24 52 Z" fill="${accent}"/>`);
      parts.push(`<path d="M24 44 L40 44" stroke="${white}" stroke-width="1" opacity="0.4" stroke-dasharray="2 2"/>`);
    } else if (neckStyle === 'collar') {
      parts.push(`<path d="M18 43 Q32 51 46 43 L44 49 Q32 57 20 49 Z" fill="${accentDeep}"/>`);
      parts.push(`<path d="M21 45 Q32 52 43 45" fill="none" stroke="${white}" stroke-width="1.1" opacity="0.45"/>`);
    } else if (neckStyle === 'necklace') {
      parts.push(`<path d="M20 43 Q32 52 44 43" fill="none" stroke="${accent}" stroke-width="1.7" stroke-dasharray="2.4 1.8"/>`);
      parts.push(`<path d="M32 50 L29.4 54 L32 58 L34.6 54 Z" fill="${accentDeep}" stroke="${white}" stroke-width="0.7"/>`);
    }

    // Beak (drawn before face patches? face patches behind beak).
    if (breed.faceDisc) {
      parts.push(`<circle cx="25.4" cy="28" r="10.2" fill="${breed.faceDisc}"/><circle cx="38.6" cy="28" r="10.2" fill="${breed.faceDisc}"/>`);
    }
    if (breed.faceMask) {
      parts.push(`<path d="M21 25 Q32 20 43 25 L39 37 Q32 39 25 37 Z" fill="${breed.faceMask}"/>`);
    }
    if (breed.facePatch) {
      parts.push(`<ellipse cx="32" cy="29.5" rx="10.5" ry="10" fill="${breed.facePatch}"/>`);
      if (breed.id === 'parrot') {
        parts.push(`<path d="M20 25 Q25 22 31 23" fill="none" stroke="${breed.shade}" stroke-width="1.2" opacity="0.45"/>`);
      }
    }
    if (breed.cheek) {
      parts.push(`<circle cx="22.5" cy="31.5" r="2.7" fill="${breed.cheek}"/><circle cx="41.5" cy="31.5" r="2.7" fill="${breed.cheek}"/>`);
    }
    if (breed.throat) {
      parts.push(`<ellipse cx="32" cy="36.5" rx="6.5" ry="4.6" fill="${breed.throat}"/>`);
    }

    // Crests and ear tufts sit behind the head.
    if (breed.tufts) {
      parts.push(`<path d="M20 18 L15.5 8 L26.5 14 Z" fill="${headColor}" stroke="${breed.shade}" stroke-width="1.3" stroke-linejoin="round"/>`);
      parts.push(`<path d="M44 18 L48.5 8 L37.5 14 Z" fill="${headColor}" stroke="${breed.shade}" stroke-width="1.3" stroke-linejoin="round"/>`);
    }
    if (breed.crest === 'tall') {
      parts.push(`<path d="M24 17 C21 9 23 4 27 1 C26.5 7 28.5 11 31 17 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
      parts.push(`<path d="M30 16 C30 7 33 2 37 0 C36 6 37 11 39 16 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
      parts.push(`<path d="M38 18 C41 11 44 8 47 7 C45 11 44 15 43 19 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
    } else if (breed.crest === 'tuft') {
      parts.push(`<path d="M24 17 L21 5 L28 13 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
      parts.push(`<path d="M32 15 L33 2 L38 13 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
      parts.push(`<path d="M40 17 L46 6 L45 18 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2" stroke-linejoin="round"/>`);
    } else if (breed.crest === 'cockatoo') {
      parts.push(`<path d="M27 16 C25 8 27 3 32 1 C30 6 30 11 32 16 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2"/>`);
      parts.push(`<path d="M34 17 C38 8 42 5 47 4 C43 8 40 12 38 18 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2"/>`);
      parts.push(`<path d="M22 18 C20 11 21 7 24 4 C24 9 25 13 27 17 Z" fill="${breed.body}" stroke="${breed.shade}" stroke-width="1.2"/>`);
      parts.push(`<circle cx="32" cy="2.4" r="1.8" fill="#f2d14a"/><circle cx="46" cy="4.2" r="1.6" fill="#f2d14a"/><circle cx="24" cy="4.4" r="1.5" fill="#f2d14a"/>`);
    }

    // Head.
    if (breed.bigEyes) {
      parts.push(`<ellipse cx="32" cy="28" rx="17" ry="15" fill="${headColor}" stroke="${breed.shade}" stroke-width="1.6"/>`);
    } else {
      parts.push(`<circle cx="32" cy="28" r="15" fill="${headColor}" stroke="${breed.shade}" stroke-width="1.6"/>`);
    }
    parts.push(`<path d="M18.5 21 Q23 16 29 15.5" fill="none" stroke="${white}" stroke-width="2" stroke-linecap="round" opacity="0.32"/>`);

    // Eyes.
    const eyeY = 26.8;
    const eyeStyle = breed.bigEyes ? 'owl' : Math.floor(rand() * 4);
    const winkLeft = eyeStyle === 2 && rand() < 0.5;
    for (const ex of [25.8, 38.2]) {
      const closed = eyeStyle === 2 && ((ex < 32) === winkLeft);
      if (eyeStyle === 'owl') {
        parts.push(`<circle cx="${ex}" cy="${eyeY + 0.4}" r="5.6" fill="${breed.eye}" stroke="${ink}" stroke-width="1.3"/><circle cx="${ex}" cy="${eyeY + 0.4}" r="2.7" fill="${ink}"/><circle cx="${(ex - 1.2).toFixed(1)}" cy="${(eyeY - 0.8).toFixed(1)}" r="1" fill="${white}"/>`);
      } else if (eyeStyle === 1 || closed) {
        parts.push(`<path d="M${(ex - 4).toFixed(1)} ${(eyeY + 1).toFixed(1)} Q${ex} ${(eyeY - 3.2).toFixed(1)} ${(ex + 4).toFixed(1)} ${(eyeY + 1).toFixed(1)}" fill="none" stroke="${ink}" stroke-width="2.3" stroke-linecap="round"/>`);
      } else {
        const r = eyeStyle === 3 ? 4.6 : 4.1;
        parts.push(`<circle cx="${ex}" cy="${eyeY}" r="${r}" fill="${white}" stroke="${ink}" stroke-width="0.9"/><circle cx="${(ex + 0.5).toFixed(1)}" cy="${(eyeY + 0.4).toFixed(1)}" r="${(r * 0.52).toFixed(1)}" fill="${breed.eye === '#f2f5fa' ? ink : breed.eye}"/><circle cx="${(ex - 1).toFixed(1)}" cy="${(eyeY - 1.2).toFixed(1)}" r="${(r * 0.22).toFixed(1)}" fill="${white}"/>`);
      }
    }

    // Beak.
    if (breed.beakType === 'hook') {
      parts.push(`<path d="M27 30.5 C29.5 29.4 34.5 29.4 37 30.5 C37.6 35.5 35.6 39.8 31.2 41.2 C33.4 38 33.7 34.8 32.4 33.1 C30.4 33.4 28.6 32.5 27 30.5 Z" fill="${breed.beak}" stroke="${breed.shade}" stroke-width="1" stroke-linejoin="round"/>`);
    } else if (breed.beakType === 'long') {
      parts.push(`<path d="M30.4 31 L33.6 31 L32.2 45.5 Z" fill="${breed.beak}" stroke="${breed.shade}" stroke-width="0.9" stroke-linejoin="round"/>`);
      parts.push(`<path d="M31.7 32 L31.7 43" stroke="${white}" stroke-width="0.8" opacity="0.3"/>`);
    } else {
      parts.push(`<path d="M32 30.2 L27.4 34.9 L32 39.6 L36.6 34.9 Z" fill="${breed.beak}" stroke="${breed.shade}" stroke-width="1" stroke-linejoin="round"/>`);
      parts.push(`<path d="M27.8 34.9 L36.2 34.9" stroke="${breed.shade}" stroke-width="0.9" opacity="0.5"/>`);
    }

    // Glasses / monocle.
    const glassesRoll = rand();
    const useMonocle = glassesRoll > 0.86;
    if (useMonocle) {
      parts.push(`<circle cx="38.2" cy="${eyeY}" r="6.4" fill="none" stroke="${accent}" stroke-width="2"/>`);
      parts.push(`<path d="M44.6 28 Q49 35 43 42" fill="none" stroke="${accent}" stroke-width="1.2" opacity="0.8"/>`);
    } else if (glassesRoll < 0.42) {
      const style = Math.floor(rand() * 3);
      if (style === 0) {
        parts.push(`<g fill="none" stroke="${ink}" stroke-width="1.8"><circle cx="25.8" cy="${eyeY}" r="5.8"/><circle cx="38.2" cy="${eyeY}" r="5.8"/><path d="M31.6 ${eyeY} L32.4 ${eyeY} M20 ${eyeY} L16.5 ${eyeY - 1.5} M44 ${eyeY} L47.5 ${eyeY - 1.5}"/></g>`);
      } else if (style === 1) {
        parts.push(`<g fill="none" stroke="${ink}" stroke-width="1.8"><rect x="18.8" y="${eyeY - 4.6}" width="13" height="9.2" rx="2.4"/><rect x="32.2" y="${eyeY - 4.6}" width="13" height="9.2" rx="2.4"/><path d="M31.8 ${eyeY} L32.2 ${eyeY} M18.8 ${eyeY - 1} L16 ${eyeY - 2} M45.2 ${eyeY - 1} L48 ${eyeY - 2}"/></g>`);
      } else {
        parts.push(`<g fill="${ink}" opacity="0.9"><rect x="18.6" y="${eyeY - 4.2}" width="14" height="8.6" rx="3"/><rect x="31.4" y="${eyeY - 4.2}" width="14" height="8.6" rx="3"/></g><path d="M31 ${eyeY} L32 ${eyeY}" stroke="${ink}" stroke-width="2.4"/><path d="M21.5 ${eyeY - 2} L26.5 ${eyeY - 2.8} M34.5 ${eyeY - 2} L39.5 ${eyeY - 2.8}" stroke="${white}" stroke-width="1.1" opacity="0.45"/>`);
      }
    }

    // Headwear.
    const canWearHat = breed.crest !== 'tall' && breed.crest !== 'cockatoo' && !breed.tufts;
    const hatRoll = rand();
    if (canWearHat && hatRoll < 0.48) {
      const hatStyle = Math.floor(rand() * 6);
      if (hatStyle === 0) {
        parts.push(`<path d="M17 19 Q17 6.5 32 6.5 Q47 6.5 47 19 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.2"/><rect x="15.5" y="17.5" width="33" height="5" rx="2.5" fill="${accentDeep}"/><path d="M23 9 L23 17 M32 7 L32 17 M41 9 L41 17" stroke="${white}" stroke-width="1" opacity="0.28"/><circle cx="32" cy="4.4" r="3" fill="${white}"/>`);
      } else if (hatStyle === 1) {
        parts.push(`<path d="M17.5 18.5 Q17.5 5 32 5 Q46.5 5 46.5 18.5 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.2"/><path d="M32 16 Q46 15 51.5 20.5 Q43 23 31 20.5 Z" fill="${accentDeep}"/><circle cx="32" cy="5.2" r="2.2" fill="${white}"/>`);
      } else if (hatStyle === 2) {
        parts.push(`<rect x="16.5" y="12.5" width="31" height="4" rx="2" fill="${ink}"/><rect x="21.5" y="1.5" width="21" height="12" rx="2" fill="${ink}"/><rect x="21.5" y="9" width="21" height="3" fill="${accent}"/>`);
      } else if (hatStyle === 3) {
        parts.push(`<path d="M32 0.5 L19.5 18.5 Q32 14.5 44.5 18.5 Z" fill="${accent}" stroke="${accentDeep}" stroke-width="1.2" stroke-linejoin="round"/><ellipse cx="32" cy="18.6" rx="17" ry="3.2" fill="${accentDeep}"/><circle cx="28" cy="9" r="1.1" fill="${white}" opacity="0.75"/><circle cx="35" cy="12.5" r="0.9" fill="${white}" opacity="0.65"/>`);
      } else if (hatStyle === 4) {
        parts.push(`<path d="M16 22 Q32 0.5 48 22" fill="none" stroke="${ink}" stroke-width="3" stroke-linecap="round"/><rect x="11.5" y="19" width="8.5" height="13" rx="4" fill="${accent}" stroke="${ink}" stroke-width="1.3"/><rect x="44" y="19" width="8.5" height="13" rx="4" fill="${accent}" stroke="${ink}" stroke-width="1.3"/>`);
      } else {
        parts.push(`<ellipse cx="32" cy="10.5" rx="16.5" ry="8" fill="${accent}" stroke="${accentDeep}" stroke-width="1.2"/><path d="M32 3.2 L32 0.6" stroke="${accentDeep}" stroke-width="1.6" stroke-linecap="round"/><path d="M22 11.5 Q32 14 42 11.5" fill="none" stroke="${white}" stroke-width="1.1" opacity="0.35"/>`);
      }
    } else if (!canWearHat && hatRoll > 0.8) {
      // Flower crown for crested/tufted birds.
      parts.push(`<path d="M18 18.5 Q32 14 46 18.5" fill="none" stroke="#4f9b57" stroke-width="2.2"/>`);
      for (const [fx, fy, fc] of [[20, 17, accent], [26, 15.2, white], [32, 14.5, accent], [38, 15.2, white], [44, 17, accent]]) {
        parts.push(`<circle cx="${fx}" cy="${fy}" r="2.1" fill="${fc}"/><circle cx="${fx}" cy="${fy}" r="0.9" fill="${accentDeep}"/>`);
      }
    }

    return { parts, hue, accent, accentDeep, breed };
  }

  function avatarBackgroundParts(seedKey, hue, accent) {
    const rand = seededRandom(`${seedKey}|background`);
    const bgA = hslColor(hue, 44, 20);
    const bgB = hslColor((hue + 26) % 360, 60, 38);
    const dark = hslColor(hue, 46, 14);
    const parts = [];
    parts.push(`<circle cx="32" cy="32" r="32" fill="${bgA}"/>`);
    parts.push(`<circle cx="32" cy="32" r="30" fill="none" stroke="${bgB}" stroke-width="2.5" opacity="0.8"/>`);
    const dots = 3 + Math.floor(rand() * 4);
    for (let i = 0; i < dots; i += 1) {
      const a = rand() * Math.PI * 2;
      const r = 21 + rand() * 8;
      parts.push(`<circle cx="${(32 + Math.cos(a) * r).toFixed(1)}" cy="${(32 + Math.sin(a) * r).toFixed(1)}" r="${(1.1 + rand() * 1.5).toFixed(1)}" fill="${accent}" opacity="0.22"/>`);
    }
    // A couple of distant flock chevrons for the Stormo feeling.
    parts.push(`<path d="M11 17 Q13.2 14.2 15.4 17 Q17.6 14.2 19.8 17" fill="none" stroke="${dark}" stroke-width="1.3" stroke-linecap="round" opacity="0.55"/>`);
    parts.push(`<path d="M45 48 Q46.8 45.8 48.6 48 Q50.4 45.8 52.2 48" fill="none" stroke="${dark}" stroke-width="1.2" stroke-linecap="round" opacity="0.45"/>`);
    return parts;
  }

  function generateAgentAvatarSvg(seed, master) {
    const figure = buildBirdFigure(seed, master);
    const parts = avatarBackgroundParts(seed, figure.hue, figure.accent);
    parts.push(...figure.parts);
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" aria-hidden="true" focusable="false">${parts.join('')}</svg>`;
  }

  function agentAvatarSvg(chat, opts = {}) {
    const master = Boolean(opts.master ?? (chat?.team_role === 'master'));
    const key = agentAvatarCacheKey(chat, master);
    return avatarSvgFromCache(key, () => generateAgentAvatarSvg(key, master));
  }

  function generateTeamAvatarSvg(seed, memberSeeds, hasLead) {
    const rand = seededRandom(`${seed}|team-bg`);
    const h1 = Math.floor(rand() * 360);
    const accent = hslColor((h1 + 165) % 360, 82, 66);
    const parts = avatarBackgroundParts(`${seed}|team`, h1, accent);
    const centerSeed = memberSeeds[0] || seed;
    const leftSeed = memberSeeds[1] || `${seed}-left`;
    const rightSeed = memberSeeds[2] || `${seed}-right`;
    const birds = [
      { key: `${leftSeed}|team`, cx: 14, cy: 42, scale: 0.41, master: false },
      { key: `${rightSeed}|team`, cx: 50, cy: 42, scale: 0.41, master: false },
      { key: `${centerSeed}|team`, cx: 32, cy: 49, scale: 0.61, master: hasLead },
    ];
    for (const bird of birds) {
      const figure = buildBirdFigure(bird.key, bird.master);
      parts.push(`<g transform="translate(${bird.cx} ${bird.cy}) scale(${bird.scale}) translate(-32 -46)">${figure.parts.join('')}</g>`);
    }
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" aria-hidden="true" focusable="false">${parts.join('')}</svg>`;
  }

  function teamAvatarSvg(teamId, teamName, members = []) {
    const master = members.find((m) => m.team_role === 'master');
    const ordered = [...(master ? [master] : []), ...members.filter((m) => m !== master)];
    const seeds = ordered.map((m) => avatarSeedForChat(m));
    if (!seeds.length) seeds.push(String(teamId || teamName || 'team'));
    const key = `team|${teamId || teamName || ''}|${teamName || ''}|${seeds.slice(0, 3).join(',')}`;
    return avatarSvgFromCache(key, () => generateTeamAvatarSvg(key, seeds, Boolean(master)));
  }

  function avatarHtmlForChat(chat, opts = {}) {
    const tag = opts.tag || 'div';
    const classes = ['avatar'];
    if (opts.small) classes.push('small');
    if (opts.large) classes.push('large');
    const svg = agentAvatarSvg(chat, { master: chat?.team_role === 'master' });
    const dot = opts.dot === false ? '' : `<span class="status-dot ${escapeHtml(chat?.status || 'unknown')}"></span>`;
    return `<${tag} class="${classes.join(' ')}">${svg}${dot}</${tag}>`;
  }

  function selectedChat() {
    return state.chats.find((c) => c.id === selectedId) || null;
  }

  // ---------- Connection / state ----------
  let pendingStateView = null;
  let stateApplyRaf = 0;

  function queueStateApply(next) {
    pendingStateView = next;
    if (stateApplyRaf) return;
    stateApplyRaf = requestAnimationFrame(() => {
      stateApplyRaf = 0;
      const pending = pendingStateView;
      pendingStateView = null;
      if (pending) applyState(pending);
    });
  }

  function connectEvents() {
    const source = new EventSource('/api/events');
    source.addEventListener('state', (event) => {
      try {
        queueStateApply(JSON.parse(event.data));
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
    const text = overrideText || (connected ? `Connected · Roost ${state.roost_version || ''}`.trim() : 'Offline');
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
      messagesFollowing = true;
      els.messages.innerHTML = '';
      updateGoToBottomButton();
    }
    setConnectionBadge(Boolean(state.connected), state.connected ? null : (state.error ? 'Roost offline' : 'Reconnecting…'));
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
      st = { query: '', collapsed: new Set(), selected: new Set(), toolSelected: new Set(), toolRestore: null };
      skillPickerStates.set(el, st);
    }
    if (!(st.selected instanceof Set)) st.selected = new Set(Array.isArray(st.selected) ? st.selected : []);
    if (!(st.toolSelected instanceof Set)) st.toolSelected = new Set(Array.isArray(st.toolSelected) ? st.toolSelected : []);
    if (st.toolRestore === undefined) st.toolRestore = null;
    else if (st.toolRestore && !(st.toolRestore instanceof Set)) {
      st.toolRestore = new Set(Array.isArray(st.toolRestore) ? st.toolRestore : []);
    }
    return st;
  }

  function skillToolButtonTitle(skillName, selected, toolOn) {
    if (!selected) return `Select ${skillName} first to allow or block its bundled tools`;
    return toolOn
      ? `Bundled tools allowed for ${skillName} — click to block scripts/binaries`
      : `Bundled tools blocked (read-only) for ${skillName} — click to allow scripts/binaries`;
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
      st.selected = new Set(opts.selectedIds.map(String).filter((id) => validIds.has(id)));
    } else if (allSelected) {
      st.selected = new Set(skills.map((s) => s.id));
    }
    if (Array.isArray(opts.toolIds)) {
      st.toolSelected = new Set(opts.toolIds.map(String).filter((id) => st.selected.has(id)));
      st.toolRestore = null;
    }
    for (const id of [...st.toolSelected]) {
      if (!st.selected.has(id)) st.toolSelected.delete(id);
    }
    if (st.toolRestore instanceof Set) {
      st.toolRestore = new Set([...st.toolRestore].filter((id) => st.selected.has(id)));
      if (!st.toolRestore.size) st.toolRestore = null;
    }
    const selected = st.selected;
    if (!skills.length) {
      el.innerHTML = `<span class="skill-empty">No skills found. Upload an archive or add a folder containing SKILL.md to ./user-skills on the host${skillsLoaded ? '' : ' (loading…)'}.</span>`;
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
    const checkedCount = [...selected].filter((id) => validIds.has(id)).length;
    const toolCount = [...st.toolSelected].filter((id) => selected.has(id) && validIds.has(id)).length;
    const hasRestore = st.toolRestore instanceof Set && st.toolRestore.size > 0;
    const toolToggleTitle = toolCount
      ? 'Disable all skill tools (click again to restore the previous selection)'
      : (hasRestore ? 'Restore the previously enabled skill tools' : 'No skill tools enabled');
    const folderHtml = groups.map((group) => {
      const collapsed = !query && st.collapsed.has(group.key);
      const rows = group.skills.map((skill) => {
        const desc = skill.description || '';
        const sessionOnly = skill.saved === false;
        const checked = selected.has(skill.id);
        const leaf = skillLabel(skill.id);
        const skillName = skill.name || leaf;
        const toolOn = checked && st.toolSelected.has(skill.id);
        return `<div class="skill-option ${checked ? '' : 'unselected'}">
          <label class="skill-option-main">
            <input type="checkbox" value="${escapeHtml(skill.id)}" ${checked ? 'checked' : ''}>
            <span class="skill-option-icon">📄</span>
            <span class="skill-option-text">
              <strong>${escapeHtml(skillName)}${sessionOnly ? '<span class="skill-option-tag">session only</span>' : ''} <span class="muted">· ${escapeHtml(skill.id)}</span></strong>
              <small>${escapeHtml(desc)}</small>
            </span>
          </label>
          <button type="button" class="skill-tool-toggle ${toolOn ? 'active' : ''}" data-skill-tool="${escapeHtml(skill.id)}" aria-pressed="${toolOn ? 'true' : 'false'}" aria-label="${escapeHtml(skillToolButtonTitle(skillName, checked, toolOn))}" title="${escapeHtml(skillToolButtonTitle(skillName, checked, toolOn))}" ${checked ? '' : 'disabled'}>🔧</button>
        </div>`;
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
        <span class="muted">${scored.length} of ${skills.length} skill${skills.length === 1 ? '' : 's'} · <span data-skills-checked>${checkedCount} selected · ${toolCount} tool${toolCount === 1 ? '' : 's'} allowed</span></span>
        <span class="skills-picker-actions">
          <button type="button" class="btn ghost small icon-btn skill-tool-toggle-all ${toolCount ? 'active' : ''}" data-skills-tool-off aria-label="${escapeHtml(toolToggleTitle)}" title="${escapeHtml(toolToggleTitle)}" ${toolCount || hasRestore ? '' : 'disabled'}>${hasRestore && !toolCount ? '↩' : '🔧'}</button>
          <button type="button" class="btn ghost small icon-btn" data-skills-tool-all aria-label="Enable bundled tools for all selected skills" title="Enable bundled tools for all selected skills" ${checkedCount ? '' : 'disabled'}>🛠️</button>
          <button type="button" class="btn ghost small icon-btn" data-skills-all aria-label="Enable all skills currently shown" title="Enable all skills currently shown">✅</button>
          <button type="button" class="btn ghost small icon-btn" data-skills-none aria-label="Clear all skill selections" title="Clear all skill selections">🧹</button>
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
    return [...el.querySelectorAll('.skill-option-main input[type="checkbox"]:checked')].map((cb) => cb.value);
  }

  function selectedSkillToolIds(el) {
    const st = pickerStateFor(el);
    return [...st.toolSelected].filter((id) => st.selected.has(id));
  }

  function updateSkillPickerCount(el) {
    const st = pickerStateFor(el);
    const countEl = el.querySelector('[data-skills-checked]');
    if (!countEl) return;
    const ids = new Set(pickerSkills().map((s) => s.id));
    const count = [...st.selected].filter((id) => ids.has(id)).length;
    const toolCount = [...st.toolSelected].filter((id) => st.selected.has(id) && ids.has(id)).length;
    countEl.textContent = `${count} selected · ${toolCount} tool${toolCount === 1 ? '' : 's'} allowed`;
  }

  function applySkillSelectionToPicker(el, ids, toolIds) {
    const wanted = Array.isArray(ids) ? ids.map(String) : [];
    const available = new Set(pickerSkills().map((s) => s.id));
    const valid = wanted.filter((id) => available.has(id));
    const missing = wanted.filter((id) => !available.has(id));
    const opts = { selectedIds: valid };
    if (Array.isArray(toolIds)) opts.toolIds = toolIds.map(String);
    renderSkillsPicker(el, opts);
    if (missing.length) {
      toast(`${missing.length} template skill${missing.length === 1 ? '' : 's'} not available: ${missing.join(', ')}`, 'error');
    }
  }

  function resolvedSkillToolIds(item) {
    const skills = Array.isArray(item?.skills) ? item.skills.map(String) : [];
    if (Array.isArray(item?.skill_tools)) {
      const wanted = new Set(item.skill_tools.map(String));
      return skills.filter((id) => wanted.has(id));
    }
    return item?.allow_skill_tools === true ? skills.slice() : [];
  }

  function updateTeamManagementControls() {
    const enabled = Boolean(els.ntEnableTeamManagement?.checked);
    if (els.ntMaxSpawnedAgents) {
      els.ntMaxSpawnedAgents.disabled = !enabled;
      if (enabled) {
        const parsed = Number.parseInt(els.ntMaxSpawnedAgents.value, 10);
        if (!Number.isFinite(parsed) || parsed < 1) els.ntMaxSpawnedAgents.value = '4';
        if (parsed > MAX_TEAM_MEMBERS) els.ntMaxSpawnedAgents.value = String(MAX_TEAM_MEMBERS);
      }
    }
  }

  function setTeamManagementSkillSelected(selected) {
    if (!els.ntSkills) return;
    const available = pickerSkills().some((s) => s.id === TEAM_MANAGEMENT_SKILL_ID);
    if (!available && selected) return;
    const st = pickerStateFor(els.ntSkills);
    if (selected) {
      st.selected.add(TEAM_MANAGEMENT_SKILL_ID);
    } else {
      st.selected.delete(TEAM_MANAGEMENT_SKILL_ID);
      st.toolSelected.delete(TEAM_MANAGEMENT_SKILL_ID);
    }
    renderSkillsPicker(els.ntSkills, { preserveSelection: true });
  }

  function collectTeamManagementSettings() {
    const enabled = Boolean(els.ntEnableTeamManagement?.checked);
    const parsed = Number.parseInt(els.ntMaxSpawnedAgents?.value, 10);
    const limit = Math.min(MAX_TEAM_MEMBERS, Math.max(1, Number.isFinite(parsed) ? parsed : 4));
    if (enabled && els.ntMaxSpawnedAgents) els.ntMaxSpawnedAgents.value = String(limit);
    return { enabled, max_spawned_agents: enabled ? limit : 0 };
  }

  function applyTeamManagementToForm(maxSpawned) {
    const enabled = Number(maxSpawned) > 0;
    if (els.ntEnableTeamManagement) els.ntEnableTeamManagement.checked = enabled;
    if (els.ntMaxSpawnedAgents) {
      const limit = enabled ? Math.min(MAX_TEAM_MEMBERS, Math.max(1, Number(maxSpawned))) : 4;
      els.ntMaxSpawnedAgents.value = String(limit);
    }
    updateTeamManagementControls();
    return enabled;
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
      const cb = event.target.closest('.skill-option-main input[type="checkbox"]');
      if (!cb) return;
      const st = pickerStateFor(el);
      if (cb.checked) {
        st.selected.add(cb.value);
      } else {
        st.selected.delete(cb.value);
        st.toolSelected.delete(cb.value);
        if (st.toolRestore instanceof Set) st.toolRestore.delete(cb.value);
      }
      renderSkillsPicker(el, { preserveSelection: true });
    });
    el.addEventListener('click', (event) => {
      const st = pickerStateFor(el);
      const toolBtn = event.target.closest('[data-skill-tool]');
      if (toolBtn) {
        event.preventDefault();
        const id = toolBtn.getAttribute('data-skill-tool');
        if (!id || !st.selected.has(id)) return;
        if (st.toolSelected.has(id)) st.toolSelected.delete(id);
        else st.toolSelected.add(id);
        st.toolRestore = null;
        renderSkillsPicker(el, { preserveSelection: true });
        return;
      }
      if (event.target.closest('[data-skills-tool-off]')) {
        const activeTools = [...st.toolSelected].filter((id) => st.selected.has(id));
        if (activeTools.length) {
          st.toolRestore = new Set(activeTools);
          st.toolSelected.clear();
        } else if (st.toolRestore instanceof Set && st.toolRestore.size) {
          st.toolSelected = new Set([...st.toolRestore].filter((id) => st.selected.has(id)));
          st.toolRestore = null;
        }
        renderSkillsPicker(el, { preserveSelection: true });
      } else if (event.target.closest('[data-skills-tool-all]')) {
        const valid = new Set(pickerSkills().map((s) => s.id));
        st.toolSelected = new Set([...st.selected].filter((id) => valid.has(id)));
        st.toolRestore = null;
        renderSkillsPicker(el, { preserveSelection: true });
      } else if (event.target.closest('[data-skills-all]')) {
        el.querySelectorAll('.skill-option-main input[type="checkbox"]').forEach((cb) => {
          cb.checked = true;
          st.selected.add(cb.value);
        });
        renderSkillsPicker(el, { preserveSelection: true });
      } else if (event.target.closest('[data-skills-none]')) {
        st.selected.clear();
        st.toolSelected.clear();
        st.toolRestore = null;
        el.querySelectorAll('.skill-option-main input[type="checkbox"]').forEach((cb) => { cb.checked = false; });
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

  function chatBadgeHtml(chat) {
    if (chat.status === 'blocked') return '<span class="badge blocked">!</span>';
    if (chat.status === 'exited') {
      const title = chat.restart_blocked
        ? `Unable to continue: ${chat.exit_reason || 'agent process stopped repeatedly'}`
        : (chat.exit_reason ? `Agent process stopped: ${chat.exit_reason}` : 'Agent process exited');
      return `<span class="badge exited" title="${escapeHtml(title)}">✕</span>`;
    }
    if (chat.status === 'done') return '<span class="badge done">✓</span>';
    if (chat.status === 'working' || chat.status === 'starting') return '<span class="spinner small"></span>';
    if (chat.status === 'idle') return '<span class="badge">π</span>';
    return '';
  }

  function aggregateTeamStatus(members) {
    if (!members || !members.length) return 'unknown';
    const statuses = members.map((m) => m.status || 'unknown');
    if (statuses.includes('blocked')) return 'blocked';
    if (statuses.includes('working') || statuses.includes('starting')) return 'working';
    if (statuses.includes('exited')) return 'exited';
    if (statuses.includes('done')) return 'done';
    if (statuses.includes('idle')) return 'idle';
    return statuses[0];
  }

  function teamBadgeHtml(status, count) {
    if (status === 'blocked') return '<span class="badge blocked">!</span>';
    if (status === 'exited') return '<span class="badge exited" title="One or more agent processes stopped or exited">✕</span>';
    if (status === 'done') return '<span class="badge done">✓</span>';
    if (status === 'working' || status === 'starting') return '<span class="spinner small"></span>';
    return `<span class="badge" title="${count} agent${count === 1 ? '' : 's'} in this team">${count}</span>`;
  }

  function workspaceItems(chats) {
    const items = [];
    const teamMap = new Map();
    for (const chat of chats) {
      if (chat.team_id) {
        let entry = teamMap.get(chat.team_id);
        if (!entry) {
          entry = {
            type: 'team',
            teamId: chat.team_id,
            name: chat.team_name || 'Agent team',
            members: [],
          };
          teamMap.set(chat.team_id, entry);
          items.push(entry);
        }
        entry.members.push(chat);
      } else {
        items.push({ type: 'chat', chat });
      }
    }
    return items;
  }

  function chatRowHtml(chat, opts = {}) {
    const child = Boolean(opts.child);
    const active = chat.id === selectedId ? 'active' : '';
    const lastMs = chat.last_activity_ms || chat.created_at;
    const preview = chat.preview || (chat.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet');
    const badge = chatBadgeHtml(chat);
    const roleTag = child && chat.team_role === 'master'
      ? '<span class="role-tag lead" title="Team lead (master)">lead</span>'
      : '';
    const teamTag = !child && chat.team_id
      ? `<span class="team-tag" title="${chat.team_role === 'master' ? 'Team master' : 'Team member'} · ${escapeHtml(chat.team_name || 'Team')}">${chat.team_role === 'master' ? '👑' : '👥'}</span>`
      : '';
    return `<div class="chat-row ${child ? 'team-child' : ''} ${active}" data-chat-id="${escapeHtml(chat.id)}" role="listitem" tabindex="0">
      ${avatarHtmlForChat(chat, { small: child })}
      <div class="chat-row-main">
        <div class="chat-row-top">
          <span class="chat-row-title">${escapeHtml(chat.title)}</span>
          ${roleTag}
          <span class="chat-row-time">${escapeHtml(relativeTime(lastMs))}</span>
        </div>
        <div class="chat-row-bottom">
          <span class="chat-row-preview ${chat.status === 'done' ? 'unread' : ''}">${escapeHtml(preview)}</span>
          ${badge}
          ${teamTag}
          <span class="net-tag" title="${escapeHtml(networkLabel(chat.network))}">${networkIcon(chat.network)}</span>
        </div>
      </div>
    </div>`;
  }

  function workspaceGroupHtml(group) {
    const collapsed = collapsedWorkspaces.has(group.id);
    const archived = Boolean(group.archived);
    const current = selectedChat();
    const chunks = [];
    chunks.push(`<div class="workspace-group ${collapsed ? 'collapsed' : ''} ${archived ? 'archived' : ''}" data-ws="${escapeHtml(group.id)}">`);
    chunks.push(`<div class="workspace-head" data-ws-toggle="${escapeHtml(group.id)}" title="Right-click for workspace actions">
      <span class="chev">▾</span>
      <span class="ws-label">${archived ? '📦 ' : ''}${escapeHtml(group.label)}</span>
      <span class="ws-count">${group.chats.length}</span>
      <button type="button" class="ws-menu-btn" data-ws-menu="${escapeHtml(group.id)}" title="Workspace actions" aria-label="Workspace actions">⋯</button>
    </div>`);
    chunks.push('<div class="workspace-chats">');
    for (const item of workspaceItems(group.chats)) {
      if (item.type === 'chat') {
        chunks.push(chatRowHtml(item.chat));
        continue;
      }
      const members = item.members;
      const isCollapsed = collapsedTeams.has(item.teamId);
      const selectedTeam = Boolean(current && current.team_id === item.teamId);
      const master = members.find((m) => m.team_role === 'master') || members[0] || null;
      const lastMs = Math.max(...members.map((m) => Number(m.last_activity_ms || m.created_at || 0)), 0);
      const agg = aggregateTeamStatus(members);
      const workingCount = members.filter((m) => m.status === 'working' || m.status === 'starting').length;
      const blockedCount = members.filter((m) => m.status === 'blocked').length;
      const doneCount = members.filter((m) => m.status === 'done').length;
      let activity = 'all idle';
      if (blockedCount) activity = `${blockedCount} blocked`;
      else if (workingCount) activity = `${workingCount} working`;
      else if (doneCount) activity = `${doneCount} done`;
      else if (!members.some((m) => (m.status || 'unknown') === 'idle')) activity = statusText(master || members[0] || {});
      const leadPart = master ? ` · lead: ${master.title}` : '';
      const preview = `${members.length} agent${members.length === 1 ? '' : 's'}${leadPart} · ${activity}`;
      chunks.push(`<div class="team-entry" data-team-entry="${escapeHtml(item.teamId)}">
        <div class="chat-row team-row ${selectedTeam ? 'team-selected' : ''} ${isCollapsed ? 'collapsed' : ''}" data-team-id="${escapeHtml(item.teamId)}" role="listitem" tabindex="0">
          <button type="button" class="team-collapse-btn" data-team-collapse="${escapeHtml(item.teamId)}" title="${isCollapsed ? 'Expand team members' : 'Collapse team members'}" aria-expanded="${isCollapsed ? 'false' : 'true'}" aria-label="${isCollapsed ? 'Expand' : 'Collapse'} team members"><span class="chev">▾</span></button>
          <div class="avatar team-avatar">${teamAvatarSvg(item.teamId, item.name, members)}<span class="status-dot ${escapeHtml(agg)}"></span></div>
          <div class="chat-row-main">
            <div class="chat-row-top">
              <span class="chat-row-title">${escapeHtml(item.name)}</span>
              <span class="team-title-tag">team</span>
              <span class="chat-row-time">${escapeHtml(relativeTime(lastMs))}</span>
            </div>
            <div class="chat-row-bottom">
              <span class="chat-row-preview">${escapeHtml(preview)}</span>
              ${teamBadgeHtml(agg, members.length)}
              <span class="net-tag" title="${escapeHtml(networkLabel(master?.network))}">${networkIcon(master?.network)}</span>
            </div>
          </div>
        </div>`);
      if (!isCollapsed) {
        chunks.push(`<div class="team-children" role="group" aria-label="${escapeHtml(item.name)} members">${members.map((m) => chatRowHtml(m, { child: true })).join('')}</div>`);
      }
      chunks.push('</div>');
    }
    chunks.push('</div></div>');
    return chunks.join('');
  }

  function sidebarSignature() {
    const searching = Boolean(searchQuery.trim());
    return JSON.stringify({
      selectedId,
      searchQuery,
      archivedExpanded,
      workspaces: state.workspaces,
      collapsedWorkspaces: [...collapsedWorkspaces],
      collapsedTeams: [...collapsedTeams],
      chats: state.chats.map((c) => [
        c.id,
        c.title,
        c.agent_name,
        c.workspace_id,
        c.workspace_label,
        c.workspace_number,
        c.team_id,
        c.team_name,
        c.team_role,
        c.status,
        c.status_label,
        c.exit_reason,
        c.restart_blocked,
        c.created_at,
        searching ? c.preview : '',
        c.network,
        c.model,
        c.tab_label,
        c.skills,
        c.cwd,
      ]),
    });
  }

  function updateSidebarDynamic() {
    const byId = new Map(state.chats.map((c) => [c.id, c]));
    els.chatList.querySelectorAll('[data-chat-id]').forEach((row) => {
      const chat = byId.get(row.getAttribute('data-chat-id'));
      if (!chat) return;
      const previewEl = row.querySelector('.chat-row-preview');
      if (previewEl) {
        const preview = chat.preview || (chat.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet');
        if (previewEl.textContent !== preview) previewEl.textContent = preview;
      }
      const timeEl = row.querySelector('.chat-row-time');
      if (timeEl) {
        const time = relativeTime(chat.last_activity_ms || chat.created_at);
        if (timeEl.textContent !== time) timeEl.textContent = time;
      }
    });
    els.chatList.querySelectorAll('[data-team-id]').forEach((row) => {
      const teamId = row.getAttribute('data-team-id');
      const members = state.chats.filter((c) => c.team_id === teamId);
      if (!members.length) return;
      const timeEl = row.querySelector('.chat-row-time');
      if (!timeEl) return;
      const lastMs = Math.max(...members.map((m) => Number(m.last_activity_ms || m.created_at || 0)), 0);
      const time = relativeTime(lastMs);
      if (timeEl.textContent !== time) timeEl.textContent = time;
    });
  }

  function renderSidebar() {
    const signature = sidebarSignature();
    if (signature === lastSidebarSignature) {
      updateSidebarDynamic();
      return;
    }
    lastSidebarSignature = signature;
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
    localStorage.setItem('stormo-selected', id);
    if (changed) {
      currentMessagesRevision = null;
      selectedMessages = [];
      blockedTerminalFetchedFor = null;
      messagesFollowing = true;
      els.messages.innerHTML = '';
      updateGoToBottomButton();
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

  function selectTeam(teamId) {
    const members = state.chats.filter((c) => c.team_id === teamId);
    if (!members.length) return;
    const layout = teamLayout(teamId, members);
    layout.hidden = [];
    layout.maximized = null;
    saveTeamLayout(teamId, layout);
    if (collapsedTeams.delete(teamId)) {
      localStorage.setItem('stormo-collapsed-teams', JSON.stringify([...collapsedTeams]));
    }
    const current = selectedChat();
    const target = current && current.team_id === teamId
      ? current
      : (members.find((m) => m.team_role === 'master') || members[0]);
    selectChat(target.id);
  }

  // ---------- Main chat view ----------
  function renderMain() {
    const chat = selectedChat();
    if (!chat) {
      els.emptyState.classList.remove('hidden');
      els.chatView.classList.add('hidden');
      stopTerminalPolling();
      closeFilesDrawer();
      return;
    }
    els.emptyState.classList.add('hidden');
    els.chatView.classList.remove('hidden');
    if (!els.filesDrawer.classList.contains('hidden') && filesChatId !== chat.id) {
      filesChatId = chat.id;
      filesPath = '';
      loadChatFiles('');
    }

    els.chatTitle.textContent = chat.title;
    const avatarKey = agentAvatarCacheKey(chat, chat.team_role === 'master');
    if (els.chatAvatar.dataset.avatarKey !== avatarKey) {
      els.chatAvatar.innerHTML = agentAvatarSvg(chat, { master: chat.team_role === 'master' });
      els.chatAvatar.dataset.avatarKey = avatarKey;
    }
    els.chatAvatar.title = chat.team_role === 'master' ? 'Team lead avatar' : 'Agent avatar';
    const pillClass = `status-pill ${chat.status}`;
    if (els.statusPill.className !== pillClass) els.statusPill.className = pillClass;
    const pillLabel = statusText(chat);
    if (els.statusPill.textContent !== pillLabel) els.statusPill.textContent = pillLabel;
    const chatSkillTools = resolvedSkillToolIds(chat);
    const metaParts = [
      chat.team_name ? `👥 Team: ${chat.team_name}${chat.team_role === 'master' ? ' (you are viewing the master)' : ''}` : null,
      chat.workspace_label,
      chat.cwd,
      chat.model,
      chat.skills?.length ? `🧩 ${chat.skills.map(skillLabel).join(', ')}` : null,
      chat.skills?.length ? (chatSkillTools.length ? `🔧 Skill tools: ${chatSkillTools.map(skillLabel).join(', ')}` : '🔒 Skill tools blocked') : null,
      limitsLabel(chat.limits) || null,
    ].filter(Boolean);
    els.chatMeta.textContent = metaParts.join(' · ');
    els.chatMeta.title = metaParts.join(' · ');
    const inTeam = isTeamView(chat);
    els.teamView.classList.toggle('hidden', !inTeam);
    els.messagesWrap.classList.toggle('hidden', inTeam);
    els.messages.classList.toggle('hidden', inTeam);
    if (inTeam) {
      renderTeamView(chat);
    } else {
      delete els.teamView.dataset.structureSig;
    }

    const renderMode = renderModeFor(chat.id);
    els.renderModeBtn.textContent = renderMode === 'text' ? 'Aa Text' : 'Aa Markdown';
    els.renderModeBtn.title = renderMode === 'text'
      ? 'Showing plain text · click for properly rendered markdown'
      : 'Showing rendered markdown · click for plain text';
    els.renderModeBtn.classList.toggle('render-mode-on', renderMode === 'markdown');

    const netBtn = $('networkBtn');
    netBtn.textContent = `${networkIcon(chat.network)} Network`;
    netBtn.title = `Internet access: ${networkLabel(chat.network)} (click to configure)`;

    if (chat.limit_hit) {
      els.chatBanner.textContent = limitHitText(chat.limit_hit);
      els.chatBanner.classList.add('limit');
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.add('hidden');
    } else if (chat.status === 'exited') {
      const reason = chat.exit_reason || 'agent process exited';
      els.chatBanner.textContent = chat.restart_blocked
        ? `Unable to continue: the agent was stopped repeatedly (${reason}). Automatic restarts were stopped to avoid a loop. Send a message to restart it manually.`
        : `Agent process stopped: ${reason}. Send a message to restart it.`;
      els.chatBanner.title = chat.exit_output ? String(chat.exit_output) : reason;
      els.chatBanner.classList.remove('limit');
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.add('hidden');
    } else if (chat.status === 'blocked') {
      els.chatBanner.textContent = 'This agent is waiting for input. Use the quick keys below or open the terminal to see the prompt.';
      els.chatBanner.classList.remove('limit');
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.remove('hidden');
    } else if (!state.connected) {
      els.chatBanner.textContent = state.error || 'Roost is not connected.';
      els.chatBanner.classList.remove('limit');
      els.chatBanner.classList.remove('hidden');
      els.keyBar.classList.add('hidden');
    } else {
      els.chatBanner.classList.remove('limit');
      els.chatBanner.classList.add('hidden');
      els.keyBar.classList.add('hidden');
    }

    const isWorking = chat.status === 'working' || chat.status === 'starting';
    const isLimited = Boolean(chat.limit_hit);
    els.pauseBtn.classList.toggle('hidden', !isWorking || isLimited);
    els.cancelBtn.classList.toggle('hidden', !isWorking);
    els.messageInput.placeholder = isLimited
      ? 'Execution limit reached — this agent is stopped.'
      : chat.status === 'blocked'
        ? 'Type a reply or use the keys above…'
        : chat.status === 'exited'
          ? 'Send a message to restart the stopped agent…'
          : isWorking
            ? 'Queue guidance while the agent is working…'
            : 'Write a message…';
    els.composerHint.textContent = isLimited
      ? 'Limit reached · sending new messages is disabled'
      : chat.status === 'exited'
        ? (chat.restart_blocked
            ? 'Automatic restart paused after repeated stops · sending will restart the agent manually'
            : 'Agent stopped · sending a message restarts it and reports the error')
        : isWorking
          ? 'Agent is working · messages are queued/steer · Enter to send · ↑/↓ history'
          : 'Enter to send · Shift+Enter for a new line · ↑/↓ history';
    els.sendBtn.disabled = !state.connected || isLimited;
    els.sendBtn.title = isWorking ? 'Queue / steer message (Enter)' : 'Send (Enter)';
  }

  const messageHtmlCache = new WeakMap();
  const messageSigCache = new WeakMap();
  const messageListState = new WeakMap();
  const lazyTextCache = new Map();

  function lazyTextAttr(chat, msg, kind, text, index = 0) {
    const key = `${chat.id}|${msg.id}|${kind}|${index}`;
    lazyTextCache.set(key, String(text ?? ''));
    return ` data-lazy-text="${escapeHtml(key)}"`;
  }

  function hydrateLazyText(root) {
    if (!root) return;
    const els = root.matches?.('[data-lazy-text]')
      ? [root]
      : root.querySelectorAll?.('[data-lazy-text]') || [];
    els.forEach((el) => {
      const key = el.getAttribute('data-lazy-text');
      if (key && lazyTextCache.has(key)) el.textContent = lazyTextCache.get(key);
      el.removeAttribute('data-lazy-text');
    });
  }

  function messageSignature(msg) {
    let sig = messageSigCache.get(msg);
    if (sig === undefined) {
      sig = JSON.stringify(msg);
      messageSigCache.set(msg, sig);
    }
    return sig;
  }

  function resetMessageList(container) {
    if (!container) return;
    messageListState.delete(container);
    delete container.dataset.msgListKey;
  }

  function dayDividerHtml(ms) {
    return `<div class="day-divider">${escapeHtml(new Date(ms).toLocaleDateString([], { weekday: 'short', month: 'short', day: 'numeric' }))}</div>`;
  }

  function singleMessageHtml(chat, msg, opts) {
    const renderMode = opts.renderMode;
    const ms = parseTimestamp(msg);
    const time = ms ? formatTime(ms) : '';
    if (msg.role === 'user') {
      const copyBtn = msg.text ? copyButtonHtml(msg, 'Copy message') : '';
      return `<div class="msg user" data-msg-id="${escapeHtml(msg.id)}">
          <div class="bubble">${renderChatText(msg.text, chat.id, renderMode)}${renderImagesHtml(msg.images)}</div>
          <div class="msg-meta">${escapeHtml(time)} <span class="ticks">✓</span>${copyBtn}</div>
        </div>`;
    }
    if (msg.role === 'assistant') {
      const parts = [];
      if (msg.thinking) {
        const thinkingText = String(msg.thinking);
        const lazyThinking = thinkingText.length > 8192;
        parts.push(`<details class="thinking"><summary>Thinking</summary><div class="thinking-body"${lazyThinking ? lazyTextAttr(chat, msg, 'thinking', thinkingText) : ''}>${lazyThinking ? '' : escapeHtml(thinkingText)}</div></details>`);
      }
      if (msg.tool_calls?.length) {
        for (let tcIndex = 0; tcIndex < msg.tool_calls.length; tcIndex += 1) {
          const tc = msg.tool_calls[tcIndex];
          const args = String(tc.arguments || '');
          const lazyArgs = args.length > 4096;
          parts.push(`<details class="toolcall"><summary><span class="tool-name">⚙ ${escapeHtml(tc.name || 'tool')}</span> <span class="muted">· ${escapeHtml((tc.id || '').slice(0, 18))}</span></summary><pre class="tool-args"${lazyArgs ? lazyTextAttr(chat, msg, 'toolarg', args, tcIndex) : ''}>${lazyArgs ? '' : escapeHtml(args)}</pre></details>`);
        }
      }
      if (msg.images?.length) {
        parts.push(renderImagesHtml(msg.images));
      }
      if (msg.text) {
        parts.push(renderChatText(msg.text, chat.id, renderMode));
      }
      if (msg.error_message) {
        parts.push(`<div class="msg-aborted"><strong>${msg.stop_reason === 'aborted' ? 'Interrupted' : 'Model error'}:</strong> ${escapeHtml(msg.error_message)}</div>`);
      }
      if (!parts.length) {
        parts.push(`<div class="md-body"><p class="muted">${msg.stop_reason === 'aborted' ? 'Run cancelled.' : 'No text content.'}</p></div>`);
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
      const copyBtn = msg.text ? copyButtonHtml(msg, 'Copy answer') : '';
      return `<div class="msg assistant" data-msg-id="${escapeHtml(msg.id)}">
          <div class="bubble ${aborted ? 'stopped' : ''}">${parts.join('')}</div>
          <div class="msg-meta">${metaBits.length ? `<span class="msg-meta-text">${metaBits.join(' · ')}</span>` : ''}${copyBtn}</div>
        </div>`;
    }
    if (msg.role === 'tool') {
      const errClass = msg.is_error ? 'error' : '';
      const title = `🔧 ${msg.tool_name || 'tool'} ${msg.is_error ? '· error' : ''}`;
      const toolText = String(msg.text || '');
      const firstBreak = toolText.indexOf('\n');
      const firstLine = firstBreak === -1 ? toolText : toolText.slice(0, firstBreak);
      const preview = firstLine.slice(0, 100) || (msg.images?.length ? '[image]' : '');
      const imagesHtml = renderImagesHtml(msg.images);
      const initiallyOpen = Boolean(msg.is_error || imagesHtml);
      const lazyText = !initiallyOpen && toolText.length > 4096;
      return `<div class="msg tool" data-msg-id="${escapeHtml(msg.id)}">
          <details class="tool-result ${errClass}" ${initiallyOpen ? 'open' : ''}>
            <summary>${escapeHtml(title)} <span class="muted">· ${escapeHtml(preview)}${toolText.length > preview.length ? '…' : ''}</span></summary>
            <pre${lazyText ? lazyTextAttr(chat, msg, 'tool', toolText) : ''}>${lazyText ? '' : escapeHtml(toolText)}</pre>
            ${imagesHtml}
          </details>
        </div>`;
    }
    if (msg.role === 'system') {
      return `<div class="msg system" data-msg-id="${escapeHtml(msg.id)}"><div class="bubble">${escapeHtml(msg.text)}</div></div>`;
    }
    return '';
  }

  function messageHtmlFor(chat, msg, opts) {
    let byKey = messageHtmlCache.get(msg);
    if (!byKey) {
      byKey = new Map();
      messageHtmlCache.set(msg, byKey);
    }
    const key = `${chat.id}\u0000${opts.compact ? 'c' : 'f'}\u0000${opts.renderMode}`;
    let html = byKey.get(key);
    if (html === undefined) {
      html = singleMessageHtml(chat, msg, opts);
      byKey.set(key, html);
    }
    return html;
  }

  function buildMessagesHtml(chat, messages, opts = {}) {
    const compact = Boolean(opts.compact);
    const renderMode = renderModeFor(chat.id);
    if (!messages.length) {
      if (compact) return '';
      const quick = [
        'Inspect the workspace and summarize what is here.',
        'Introduce yourself and list the tools you have.',
        'Check git status and report anything unexpected.',
      ];
      return `<div class="empty-chat">
        <h3>${escapeHtml(chat.title)}</h3>
        <p>${chat.status === 'starting' ? 'The Pi agent is starting inside its Roost pane…' : 'No messages yet. Send a prompt to start the conversation.'}</p>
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
          chunks.push(dayDividerHtml(ms));
        }
      }
      const html = messageHtmlFor(chat, msg, { compact, renderMode });
      if (html) chunks.push(html);
    }
    return chunks.join('');
  }

  // Renders a message list incrementally: unchanged messages keep their DOM
  // nodes, and only the changed tail (usually the streaming assistant message)
  // is re-rendered. Markdown parsing is additionally cached per message object.
  function messageListKey(chat, compact) {
    return `${chat.id}|${compact ? 'c' : 'f'}|${renderModeFor(chat.id)}`;
  }

  function messageWindowSize(compact) {
    return compact ? 120 : 300;
  }

  function syncLoadEarlierButton(container, st) {
    if (st.start > 0) {
      if (!st.loadEarlierEl || !container.contains(st.loadEarlierEl)) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'msg-load-earlier btn ghost small';
        btn.setAttribute('data-load-earlier', '1');
        st.loadEarlierEl = btn;
        container.insertBefore(btn, container.firstChild);
      }
      const label = `↑ Show earlier messages (${st.start} hidden)`;
      if (st.loadEarlierEl.textContent !== label) st.loadEarlierEl.textContent = label;
    } else if (st.loadEarlierEl) {
      if (container.contains(st.loadEarlierEl)) st.loadEarlierEl.remove();
      st.loadEarlierEl = null;
    }
  }

  function renderMessageList(container, chat, messages, opts = {}) {
    const compact = Boolean(opts.compact);
    const renderMode = renderModeFor(chat.id);
    const key = messageListKey(chat, compact);
    let st = messageListState.get(container);
    const firstAttached = st?.entries?.find((entry) => entry.nodes.length);
    const buttonDetached = st?.loadEarlierEl && !container.contains(st.loadEarlierEl);
    if (st && ((firstAttached && !container.contains(firstAttached.nodes[0])) || buttonDetached)) {
      st = null;
      container.innerHTML = '';
    }
    if (!st || st.key !== key || container.dataset.msgListKey !== key) {
      container.innerHTML = '';
      st = {
        key,
        entries: [],
        placeholder: false,
        messagesRef: null,
        start: Math.max(0, messages.length - messageWindowSize(compact)),
        renderedStart: -1,
        loadEarlierEl: null,
      };
      messageListState.set(container, st);
      container.dataset.msgListKey = key;
    }
    if (!messages.length) {
      const emptyKey = `${chat.status}|${chat.title}`;
      if (st.placeholder && st.messagesRef === messages && st.emptyKey === emptyKey) return false;
      container.innerHTML = buildMessagesHtml(chat, [], { compact });
      st.entries = [];
      st.placeholder = true;
      st.messagesRef = messages;
      st.start = 0;
      st.renderedStart = 0;
      st.emptyKey = emptyKey;
      st.loadEarlierEl = null;
      return true;
    }
    let changed = false;
    if (st.placeholder) {
      container.innerHTML = '';
      st.placeholder = false;
      st.entries = [];
      st.loadEarlierEl = null;
      st.renderedStart = -1;
      st.start = Math.max(0, messages.length - messageWindowSize(compact));
      changed = true;
    }
    if (st.start > messages.length) {
      st.start = Math.max(0, messages.length - messageWindowSize(compact));
    }
    const slice = messages.slice(st.start);
    if (st.messagesRef === messages && st.renderedStart === st.start && st.entries.length === slice.length) {
      return false;
    }
    let keep = 0;
    while (keep < st.entries.length && keep < slice.length) {
      const entry = st.entries[keep];
      const msg = slice[keep];
      if (entry.id !== msg.id) break;
      if (entry.msg !== msg) {
        const prevSig = entry.sig ?? messageSignature(entry.msg);
        const nextSig = messageSignature(msg);
        if (prevSig !== nextSig) break;
        entry.msg = msg;
        entry.sig = nextSig;
      }
      keep += 1;
    }
    if (keep < st.entries.length && keep < slice.length) {
      container.innerHTML = '';
      st.entries = [];
      st.loadEarlierEl = null;
      keep = 0;
      changed = true;
    }
    if (st.entries.length > keep) {
      for (let i = keep; i < st.entries.length; i += 1) {
        for (const node of st.entries[i].nodes) node.remove();
      }
      st.entries.length = keep;
      changed = true;
    }
    if (keep < slice.length) {
      let lastDay = '';
      if (!compact && keep > 0) {
        const prevMs = parseTimestamp(slice[keep - 1]);
        lastDay = prevMs ? new Date(prevMs).toDateString() : '';
      }
      const frag = document.createDocumentFragment();
      let appended = false;
      for (let i = keep; i < slice.length; i += 1) {
        const msg = slice[i];
        const nodes = [];
        const ms = parseTimestamp(msg);
        if (!compact) {
          const day = ms ? new Date(ms).toDateString() : '';
          if (day && day !== lastDay) {
            lastDay = day;
            const dayTpl = document.createElement('template');
            dayTpl.innerHTML = dayDividerHtml(ms);
            const dayNode = dayTpl.content.firstElementChild;
            if (dayNode) {
              nodes.push(dayNode);
              frag.appendChild(dayNode);
              appended = true;
            }
          }
        }
        const html = messageHtmlFor(chat, msg, { compact, renderMode });
        if (html) {
          const tpl = document.createElement('template');
          tpl.innerHTML = html;
          while (tpl.content.firstChild) {
            const node = tpl.content.firstChild;
            frag.appendChild(node);
            nodes.push(node);
            appended = true;
          }
        }
        st.entries.push({ id: msg.id, msg, sig: null, nodes });
      }
      if (appended) {
        container.appendChild(frag);
        changed = true;
      }
    }
    st.messagesRef = messages;
    st.renderedStart = st.start;
    syncLoadEarlierButton(container, st);
    return changed;
  }

  function expandMessageWindow(container, chat, messages, opts = {}) {
    const st = messageListState.get(container);
    if (!st) return false;
    const step = messageWindowSize(Boolean(opts.compact));
    const nextStart = Math.max(0, (st.start || 0) - step);
    if (nextStart === st.start) return false;
    const prevTop = container.scrollTop;
    const prevHeight = container.scrollHeight;
    st.start = nextStart;
    st.renderedStart = -1;
    renderMessageList(container, chat, messages, opts);
    container.scrollTop = prevTop + Math.max(0, container.scrollHeight - prevHeight);
    return true;
  }

  function isScrolledToBottom(el) {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= SCROLL_BOTTOM_THRESHOLD;
  }

  function updateGoToBottomButton() {
    if (!els.goToBottomBtn) return;
    const el = els.messages;
    const canScroll = el.scrollHeight - el.clientHeight > SCROLL_BOTTOM_THRESHOLD;
    els.goToBottomBtn.classList.toggle('hidden', !canScroll || isScrolledToBottom(el));
  }

  function scrollMessagesToBottom() {
    messagesFollowing = true;
    els.messages.scrollTop = els.messages.scrollHeight;
    updateGoToBottomButton();
  }

  function renderMessages() {
    const chat = selectedChat();
    if (!chat) return false;
    const el = els.messages;
    const prevScrollTop = el.scrollTop;
    const stick = messagesFollowing;
    const changed = renderMessageList(el, chat, selectedMessages, { compact: false });
    if (!changed) return false;
    if (stick) {
      el.scrollTop = el.scrollHeight;
    } else {
      el.scrollTop = Math.min(prevScrollTop, Math.max(0, el.scrollHeight - el.clientHeight));
    }
    updateGoToBottomButton();
    return true;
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

  function clampNumber(value, min, max, fallback) {
    const num = Number(value);
    if (!Number.isFinite(num)) return fallback;
    return Math.min(max, Math.max(min, num));
  }

  function normalizeTeamSizes(raw) {
    const source = raw && typeof raw === 'object' ? raw : {};
    const stackHeights = {};
    if (source.stackHeights && typeof source.stackHeights === 'object') {
      for (const [id, value] of Object.entries(source.stackHeights)) {
        const num = Number(value);
        if (Number.isFinite(num)) stackHeights[id] = clampNumber(num, 140, 1600, 320);
      }
    }
    const gridSpans = {};
    if (source.gridSpans && typeof source.gridSpans === 'object') {
      for (const [id, value] of Object.entries(source.gridSpans)) {
        if (!value || typeof value !== 'object') continue;
        gridSpans[id] = {
          cols: Math.round(clampNumber(value.cols, 1, 8, 1)),
          rows: Math.round(clampNumber(value.rows, 1, 6, 1)),
        };
      }
    }
    const gridHeights = {};
    if (source.gridHeights && typeof source.gridHeights === 'object') {
      for (const [id, value] of Object.entries(source.gridHeights)) {
        const num = Number(value);
        if (Number.isFinite(num)) gridHeights[id] = clampNumber(num, 150, 1600, 300);
      }
    }
    return {
      leadLeft: clampNumber(source.leadLeft, 0.25, 0.82, 0.64),
      leadTop: clampNumber(source.leadTop, 0.22, 0.82, 0.56),
      stackHeights,
      gridSpans,
      gridHeights,
    };
  }

  function normalizeCustomLayout(raw, members) {
    const memberIds = new Set(members.map((m) => m.id));
    const source = raw && typeof raw === 'object' ? raw : {};
    const cols = Math.round(clampNumber(source.cols, 1, 6, 3));
    const rows = Math.round(clampNumber(source.rows, 1, 6, Math.max(1, Math.ceil(members.length / cols))));
    const colSizes = Array.from({ length: cols }, (_, i) => {
      const value = Number(source.colSizes?.[i]);
      return Number.isFinite(value) && value > 0 ? clampNumber(value, 0.25, 8, 1) : 1;
    });
    const rowSizes = Array.from({ length: rows }, (_, i) => {
      const value = Number(source.rowSizes?.[i]);
      return Number.isFinite(value) && value > 0 ? clampNumber(value, 0.25, 8, 1) : 1;
    });
    const cells = Array.from({ length: rows }, () => Array(cols).fill(null));
    const rawCells = Array.isArray(source.cells) ? source.cells : [];
    for (let r = 0; r < rows; r += 1) {
      for (let c = 0; c < cols; c += 1) {
        const id = rawCells[r]?.[c];
        if (typeof id === 'string' && memberIds.has(id)) cells[r][c] = id;
      }
    }
    const placed = new Set(cells.flat().filter(Boolean));
    for (const member of members) {
      if (placed.has(member.id)) continue;
      let slot = null;
      for (let r = 0; r < rows && !slot; r += 1) {
        for (let c = 0; c < cols; c += 1) {
          if (!cells[r][c]) { slot = [r, c]; break; }
        }
      }
      if (!slot) break;
      cells[slot[0]][slot[1]] = member.id;
      placed.add(member.id);
    }
    return { rows, cols, cells, colSizes, rowSizes };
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
    const arrangement = TEAM_ARRANGEMENTS.includes(existing.arrangement)
      ? existing.arrangement
      : 'grid';
    const sizes = normalizeTeamSizes(existing.sizes);
    const custom = normalizeCustomLayout(existing.custom, members);
    const birds = Boolean(existing.birds);
    const layout = { order, hidden, maximized, arrangement, sizes, custom, birds };
    teamLayoutByTeam[teamId] = layout;
    return layout;
  }

  function saveTeamLayout(teamId, layout) {
    teamLayoutByTeam[teamId] = layout;
    localStorage.setItem('stormo-team-layout', JSON.stringify(teamLayoutByTeam));
  }

  function orderedTeamMembers(chat) {
    const base = teamMembersFor(chat);
    if (!chat?.team_id) return base;
    const layout = teamLayout(chat.team_id, base);
    const byId = new Map(base.map((m) => [m.id, m]));
    return layout.order.map((id) => byId.get(id)).filter(Boolean);
  }

  function isTeamView(chat) {
    return Boolean(chat?.team_id);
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

  function isPaneScrolledToBottom(el) {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= SCROLL_BOTTOM_THRESHOLD;
  }

  function captureTeamPaneScrollFor(paneEl) {
    const id = paneEl.getAttribute('data-team-pane');
    const body = paneEl.querySelector('.team-pane-body');
    if (!id || !body) return;
    const prev = teamPaneScrollState.get(id);
    teamPaneScrollState.set(id, {
      following: prev ? isPaneScrolledToBottom(body) : true,
      scrollTop: body.scrollTop,
    });
  }

  function captureTeamPaneScroll(teamId) {
    if (teamId) {
      const sideCol = els.teamPanes.querySelector('.team-side-col');
      const topStrip = els.teamPanes.querySelector('.team-top-strip');
      teamScrollerScrollState.set(teamId, {
        panes: els.teamPanes.scrollTop,
        sideCol: sideCol ? sideCol.scrollTop : 0,
        topStrip: topStrip ? topStrip.scrollLeft : 0,
      });
    }
    els.teamPanes.querySelectorAll('[data-team-pane]').forEach(captureTeamPaneScrollFor);
  }

  function rememberTeamScrollerScroll(target) {
    const chat = selectedChat();
    if (!chat?.team_id) return;
    const isPanes = target === els.teamPanes;
    const isSideCol = target.classList.contains('team-side-col');
    const isTopStrip = target.classList.contains('team-top-strip');
    if (!isPanes && !isSideCol && !isTopStrip) return;
    const state = teamScrollerScrollState.get(chat.team_id) || { panes: 0, sideCol: 0, topStrip: 0 };
    if (isPanes) state.panes = els.teamPanes.scrollTop;
    else if (isSideCol) state.sideCol = target.scrollTop;
    else state.topStrip = target.scrollLeft;
    teamScrollerScrollState.set(chat.team_id, state);
  }

  function updateTeamPaneBottomButton(paneEl, id) {
    const body = paneEl.querySelector('.team-pane-body');
    const btn = paneEl.querySelector('[data-team-bottom]');
    if (!body || !btn) return;
    const canScroll = body.scrollHeight - body.clientHeight > SCROLL_BOTTOM_THRESHOLD;
    btn.classList.toggle('hidden', !canScroll || isPaneScrolledToBottom(body));
  }

  function applyTeamPaneScrollToPane(paneEl) {
    const id = paneEl.getAttribute('data-team-pane');
    const body = paneEl.querySelector('.team-pane-body');
    if (!id || !body) return;
    const state = teamPaneScrollState.get(id);
    if (!state || state.following) {
      body.scrollTop = body.scrollHeight;
      teamPaneScrollState.set(id, { following: true, scrollTop: body.scrollTop });
    } else {
      body.scrollTop = Math.min(state.scrollTop, Math.max(0, body.scrollHeight - body.clientHeight));
      state.scrollTop = body.scrollTop;
    }
    updateTeamPaneBottomButton(paneEl, id);
  }

  function applyTeamPaneScroll(teamId) {
    if (teamId) {
      const scroller = teamScrollerScrollState.get(teamId);
      if (scroller) {
        els.teamPanes.scrollTop = scroller.panes;
        const sideCol = els.teamPanes.querySelector('.team-side-col');
        if (sideCol) sideCol.scrollTop = scroller.sideCol;
        const topStrip = els.teamPanes.querySelector('.team-top-strip');
        if (topStrip) topStrip.scrollLeft = scroller.topStrip;
      }
    }
    els.teamPanes.querySelectorAll('[data-team-pane]').forEach(applyTeamPaneScrollToPane);
  }

  function teamLeadId(visible, members) {
    const pool = visible.length ? visible : members;
    const lead = pool.find((m) => m.team_role === 'master') || pool[0];
    return lead ? lead.id : null;
  }

  function teamStructureSignature(chat, members, layout, maximized, effectiveArrangement) {
    return JSON.stringify({
      teamId: chat.team_id,
      selected: chat.id,
      teamName: chat.team_name || '',
      arrangement: layout.arrangement,
      effective: effectiveArrangement,
      maximized,
      birds: Boolean(layout.birds),
      hidden: layout.hidden,
      order: layout.order,
      sizes: layout.sizes,
      custom: layout.custom,
      members: members.map((m) => [
        m.id,
        m.title,
        m.team_role,
        m.skills || [],
        m.skill_tools || [],
        m.allow_skill_tools,
        m.limit_hit || null,
        renderModeFor(m.id),
      ]),
    });
  }

  function updateTeamPaneHeaders(members) {
    const byId = new Map(members.map((m) => [m.id, m]));
    els.teamBar.querySelectorAll('[data-team-toggle]').forEach((btn) => {
      const member = byId.get(btn.getAttribute('data-team-toggle'));
      if (!member) return;
      const dot = btn.querySelector('.status-dot');
      if (dot) {
        const cls = `status-dot ${member.status || 'unknown'}`;
        if (dot.className !== cls) dot.className = cls;
      }
    });
    els.teamPanes.querySelectorAll('[data-team-pane]').forEach((paneEl) => {
      const member = byId.get(paneEl.getAttribute('data-team-pane'));
      if (!member) return;
      const status = member.status || 'unknown';
      const label = member.status_label || status;
      const pill = paneEl.querySelector('.team-pane-head .status-pill');
      if (pill) {
        const cls = `status-pill small ${status}`;
        if (pill.className !== cls) pill.className = cls;
        if (pill.textContent !== label) pill.textContent = label;
      }
      paneEl.querySelectorAll('.team-pane-head .status-dot').forEach((dot) => {
        const cls = `status-dot ${status}`;
        if (dot.className !== cls) dot.className = cls;
      });
      const nameEl = paneEl.querySelector('.team-agent-name');
      if (nameEl && nameEl.textContent !== (member.agent_name || '')) {
        nameEl.textContent = member.agent_name || '';
      }
    });
  }

  function updateTeamPaneBody(paneEl, member) {
    const body = paneEl.querySelector('.team-pane-body');
    if (!body) return false;
    const messages = teamMessages.get(member.id) || [];
    if (!messages.length) {
      const emptyKey = `empty|${member.id}|${member.status === 'starting' ? 'starting' : 'none'}`;
      if (body.dataset.msgListKey === emptyKey) return false;
      body.innerHTML = `<div class="team-pane-empty">${member.status === 'starting' ? 'Starting Pi agent…' : 'No messages yet.'}</div>`;
      resetMessageList(body);
      body.dataset.msgListKey = emptyKey;
      return true;
    }
    return renderMessageList(body, member, messages, { compact: true });
  }

  function teamPaneBodyNeedsUpdate(paneEl, member) {
    const body = paneEl.querySelector('.team-pane-body');
    if (!body) return false;
    const messages = teamMessages.get(member.id) || [];
    if (!messages.length) {
      const emptyKey = `empty|${member.id}|${member.status === 'starting' ? 'starting' : 'none'}`;
      return body.dataset.msgListKey !== emptyKey;
    }
    const key = messageListKey(member, true);
    if (body.dataset.msgListKey !== key) return true;
    const st = messageListState.get(body);
    if (!st || st.placeholder) return true;
    return !(st.messagesRef === messages && st.entries.length === messages.length);
  }

  function updateAllTeamPaneBodies(members) {
    const byId = new Map(members.map((m) => [m.id, m]));
    let changed = false;
    els.teamPanes.querySelectorAll('[data-team-pane]').forEach((paneEl) => {
      const id = paneEl.getAttribute('data-team-pane');
      const member = byId.get(id);
      if (member && updateTeamPaneBody(paneEl, member)) changed = true;
    });
    return changed;
  }

  function renderTeamView(chat) {
    const clearArrangementClasses = () => {
      els.teamPanes.classList.remove(...TEAM_ARRANGEMENTS.map((a) => `layout-${a}`), 'lead-solo');
    };
    if (!isTeamView(chat)) {
      els.teamBar.innerHTML = '';
      els.teamPanes.innerHTML = '';
      els.teamPanes.classList.remove('maximized');
      els.birdsView.classList.add('hidden');
      els.birdsView.innerHTML = '';
      delete els.birdsView.dataset.signature;
      delete els.teamView.dataset.structureSig;
      clearArrangementClasses();
      return;
    }
    const members = orderedTeamMembers(chat);
    const layout = teamLayout(chat.team_id, members);
    const hidden = new Set(layout.hidden);
    const maximized = layout.maximized;
    const isMaximized = Boolean(maximized);
    const arrangement = layout.arrangement;
    const effectiveArrangement = isMaximized ? 'grid' : arrangement;
    const birdsOn = Boolean(layout.birds);
    const structureSig = teamStructureSignature(chat, members, layout, maximized, effectiveArrangement);
    const sameStructure = els.teamView.dataset.structureSig === structureSig;
    els.teamView.dataset.structureSig = structureSig;
    els.teamPanes.classList.toggle('maximized', isMaximized);
    clearArrangementClasses();
    if (!isMaximized) els.teamPanes.classList.add(`layout-${arrangement}`);
    els.teamPanes.style.setProperty('--lead-left-size', `${(layout.sizes.leadLeft * 100).toFixed(2)}%`);
    els.teamPanes.style.setProperty('--lead-top-size', `${(layout.sizes.leadTop * 100).toFixed(2)}%`);
    if (sameStructure) {
      updateTeamPaneHeaders(members);
      if (birdsOn) {
        renderBirdsView(chat, members, layout, members);
        return;
      }
      if (els.teamPanes.querySelector('[data-team-pane]')) {
        const byId = new Map(members.map((m) => [m.id, m]));
        els.teamPanes.querySelectorAll('[data-team-pane]').forEach((paneEl) => {
          const member = byId.get(paneEl.getAttribute('data-team-pane'));
          if (!member || !teamPaneBodyNeedsUpdate(paneEl, member)) return;
          captureTeamPaneScrollFor(paneEl);
          updateTeamPaneBody(paneEl, member);
          applyTeamPaneScrollToPane(paneEl);
        });
        return;
      }
    }
    const arrangementButtons = [
      ['grid', '▦ Grid', 'Auto-flow grid (default) · drag a pane corner to resize it'],
      ['lead-left', '◧ Lead left', 'Lead agent large on the left, other agents in a scrollable column on the right · drag the divider to resize'],
      ['lead-top', '⬒ Lead top', 'Lead agent across the top, other agents in a scrollable row below · drag the divider to resize'],
      ['stack', '☰ Stack', 'All panes stacked in one scrollable column · drag a pane bottom edge to resize'],
      ['custom', '⊞ Custom grid…', 'Build a custom grid and assign one or more spots to each pane'],
    ];
    els.teamBar.innerHTML = `
      <div class="team-bar-label">👥 <strong>${escapeHtml(chat.team_name || 'Team')}</strong>
        <span class="muted">${birdsOn
          ? '· Birds View: miniature graph of all panes · click a bird to open its pane'
          : '· click to select · double-click to focus · drag to reorder · drag dividers or corners to resize · use Layout presets'}</span>
      </div>
      <div class="team-toggles">
        <button type="button" class="btn ghost small team-layout-btn" data-team-add-agent ${members.length >= MAX_TEAM_MEMBERS ? 'disabled' : ''} title="${members.length >= MAX_TEAM_MEMBERS ? 'Team is at the 16-agent limit' : 'Add another agent to this running team'}">＋ Add agent</button>
        ${members.map((m) => {
          const isHidden = hidden.has(m.id);
          const isMaster = m.team_role === 'master';
          return `<button type="button" class="team-toggle ${isHidden ? 'off' : 'on'} ${m.id === chat.id ? 'active' : ''}" data-team-toggle="${escapeHtml(m.id)}" title="${isHidden ? 'Show' : 'Hide'} ${escapeHtml(m.title)} pane">
            <span class="avatar team-toggle-avatar">${agentAvatarSvg(m, { master: isMaster })}<span class="status-dot ${escapeHtml(m.status || 'unknown')}"></span></span>
            ${escapeHtml(m.title)}
            <span class="team-toggle-eye">${isHidden ? 'show' : 'hide'}</span>
          </button>`;
        }).join('')}
        ${maximized ? '<button type="button" class="btn ghost small team-layout-btn" data-team-restore>↩ Restore layout</button>' : ''}
        ${hidden.size ? '<button type="button" class="btn ghost small team-layout-btn" data-team-show-all>Show all panes</button>' : ''}
        <button type="button" class="btn ghost small team-layout-btn team-birds-btn ${birdsOn ? 'active' : ''}" data-team-birds title="Birds View — miniature graph of every pane and live lead/agent message traces" aria-pressed="${birdsOn}">${birdsOn ? '⊞ Back to panes' : '🕊 Birds View'}</button>
        <div class="team-layout-presets" role="group" aria-label="Pane layout">
          <span class="team-preset-label">Layout</span>
          ${arrangementButtons.map(([id, label, title]) => `<button type="button" class="team-preset-btn ${arrangement === id ? 'active' : ''}" data-team-arrangement="${id}" title="${escapeHtml(title)}" aria-pressed="${arrangement === id}">${label}</button>`).join('')}
        </div>
      </div>`;
    const visible = maximized
      ? members.filter((m) => m.id === maximized)
      : members.filter((m) => !hidden.has(m.id));
    if (birdsOn) {
      els.teamPanes.classList.add('hidden');
      els.teamPanes.innerHTML = '';
      els.birdsView.classList.remove('hidden');
      renderBirdsView(chat, members, layout, members);
      return;
    }
    if (!visible.length) {
      els.teamPanes.classList.remove('hidden');
      els.birdsView.classList.add('hidden');
      els.birdsView.innerHTML = '';
      delete els.birdsView.dataset.signature;
      els.teamPanes.innerHTML = '<div class="team-empty">All panes are hidden. Toggle a teammate above or click “Show all panes”.</div>';
      return;
    }
    els.teamPanes.classList.remove('hidden');
    els.birdsView.classList.add('hidden');
    els.birdsView.innerHTML = '';
    delete els.birdsView.dataset.signature;
    captureTeamPaneScroll(chat.team_id);
    const renderPane = (m, opts = {}) => {
      const isActive = m.id === chat.id;
      const isMaster = m.team_role === 'master';
      const isPaneMaximized = maximized === m.id;
      const status = m.status_label || m.status || 'unknown';
      const memberSkillTools = resolvedSkillToolIds(m);
      const styleParts = [];
      if (!isMaximized && effectiveArrangement === 'grid') {
        const span = layout.sizes.gridSpans[m.id];
        const height = layout.sizes.gridHeights[m.id];
        if (span?.cols > 1) styleParts.push(`grid-column: span ${span.cols}`);
        if (span?.rows > 1) styleParts.push(`grid-row: span ${span.rows}`);
        if (height) styleParts.push(`height:${height}px`, 'min-height:120px', 'max-height:none', 'align-self:start');
      }
      if (!isMaximized && effectiveArrangement === 'stack') {
        const height = layout.sizes.stackHeights[m.id];
        if (height) styleParts.push(`height:${height}px`, 'min-height:120px', 'max-height:none');
      }
      if (opts.gridArea) styleParts.push(`grid-area:${opts.gridArea}`);
      const paneStyle = styleParts.length ? ` style="${escapeHtml(styleParts.join(';'))}"` : '';
      let resizeHtml = '';
      if (!isMaximized && effectiveArrangement === 'grid') {
        resizeHtml = `<div class="team-pane-resize corner" data-team-resize-pane="${escapeHtml(m.id)}" title="Drag to resize this pane across grid columns and vertically">⤡</div>`;
      } else if (!isMaximized && effectiveArrangement === 'stack') {
        resizeHtml = `<div class="team-pane-resize stack-bar" data-team-resize-pane="${escapeHtml(m.id)}" title="Drag to resize this pane's height">⋮⋮</div>`;
      }
      return `<section class="team-pane ${isActive ? 'active' : ''} ${isPaneMaximized ? 'maximized' : ''} ${opts.lead ? 'team-lead' : ''}" data-team-pane="${escapeHtml(m.id)}" draggable="${isMaximized ? 'false' : 'true'}"${paneStyle}>
        <header class="team-pane-head">
          <div class="team-pane-title">
            <span class="team-drag-handle" data-team-drag-handle title="${isMaximized ? 'Restore the layout to drag panes' : 'Drag to reorder panes'}">⋮⋮</span>
            ${avatarHtmlForChat(m, { tag: 'span', small: true })}
            <span class="team-pane-name">${escapeHtml(m.title)}</span>
            <span class="role-badge ${isMaster ? 'master' : ''}">${isMaster ? 'MASTER' : 'member'}</span>
            ${m.skills?.length ? `<span class="skill-badge" title="Skills: ${escapeHtml(m.skills.join(', '))}">🧩 ${escapeHtml(m.skills.map(skillLabel).join(', '))}</span>` : ''}
            ${m.skills?.length ? `<span class="tool-policy-badge ${memberSkillTools.length ? 'allowed' : ''}" title="${escapeHtml(memberSkillTools.length ? `Bundled tools allowed for: ${memberSkillTools.join(', ')}` : 'Bundled skill tools blocked (read-only) for all selected skills')}">🔧 ${memberSkillTools.length ? `tools: ${escapeHtml(memberSkillTools.map(skillLabel).join(', '))}` : 'tools blocked'}</span>` : ''}
            ${m.limit_hit ? `<span class="limit-badge" title="${escapeHtml(limitHitText(m.limit_hit))}">limit reached</span>` : ''}
          </div>
          <div class="team-pane-meta">
            <span class="status-pill small ${escapeHtml(m.status || 'unknown')}">${escapeHtml(status)}</span>
            <span class="muted team-agent-name">${escapeHtml(m.agent_name || '')}</span>
            <button type="button" class="pane-btn render-mode-btn ${renderModeFor(m.id) === 'text' ? 'text-mode' : 'markdown-mode'}" data-render-toggle="${escapeHtml(m.id)}" title="Rendering ${renderModeFor(m.id) === 'text' ? 'plain text' : 'rendered markdown'} for this agent · click to toggle">${renderModeFor(m.id) === 'text' ? 'TXT' : 'MD'}</button>
            <button type="button" class="pane-btn" data-team-maximize="${escapeHtml(m.id)}" title="${isPaneMaximized ? 'Restore layout' : 'Focus this pane'}">${isPaneMaximized ? '⤡' : '⤢'}</button>
            <button type="button" class="pane-btn danger team-remove-btn" data-team-remove="${escapeHtml(m.id)}" title="Remove ${escapeHtml(m.title)} from this team" ${members.length > 1 ? '' : 'disabled'}>🗑</button>
            <button type="button" class="pane-btn" data-team-hide="${escapeHtml(m.id)}" title="Hide this pane">×</button>
          </div>
        </header>
        <div class="team-pane-body"></div>
        <button type="button" class="go-to-bottom team-pane-bottom hidden" data-team-bottom="${escapeHtml(m.id)}" title="Scroll to latest messages">↓ Bottom</button>
        <footer class="team-pane-foot">${isActive ? 'Selected · composer below targets this agent' : 'Click to select this agent'}${isPaneMaximized ? ' · double-click to restore layout' : ''}</footer>
        ${resizeHtml}
      </section>`;
    };
    if (effectiveArrangement === 'custom') {
      const custom = layout.custom;
      const visibleIds = new Set(visible.map((m) => m.id));
      const assigned = new Map();
      for (let r = 0; r < custom.rows; r += 1) {
        for (let c = 0; c < custom.cols; c += 1) {
          const id = custom.cells[r]?.[c];
          if (!id || !visibleIds.has(id)) continue;
          let box = assigned.get(id);
          if (!box) {
            box = { r1: r, c1: c, r2: r, c2: c };
            assigned.set(id, box);
          } else {
            box.r1 = Math.min(box.r1, r);
            box.c1 = Math.min(box.c1, c);
            box.r2 = Math.max(box.r2, r);
            box.c2 = Math.max(box.c2, c);
          }
        }
      }
      const panesHtml = visible
        .filter((m) => assigned.has(m.id))
        .map((m) => {
          const box = assigned.get(m.id);
          return renderPane(m, { gridArea: `${box.r1 + 1} / ${box.c1 + 1} / ${box.r2 + 2} / ${box.c2 + 2}` });
        }).join('');
      const colTemplate = custom.colSizes.map((v) => `minmax(0, ${v}fr)`).join(' ');
      const rowTemplate = custom.rowSizes.map((v) => `minmax(0, ${v}fr)`).join(' ');
      els.teamPanes.innerHTML = `<div class="custom-grid-wrap"><div class="custom-grid-stage" style="grid-template-columns:${colTemplate};grid-template-rows:${rowTemplate}">${panesHtml || '<div class="team-empty">No panes assigned to this grid.</div>'}</div></div>`;
      updateAllTeamPaneBodies(visible);
      mountCustomGridSplitters(chat, custom);
      requestAnimationFrame(() => {
        positionCustomGridSplitters(custom);
        applyTeamPaneScroll(chat.team_id);
      });
      return;
    }
    let panesHtml;
    if (effectiveArrangement === 'lead-left' || effectiveArrangement === 'lead-top') {
      const leadId = teamLeadId(visible, members);
      const lead = visible.find((m) => m.id === leadId) || visible[0];
      const others = visible.filter((m) => m.id !== lead.id);
      if (effectiveArrangement === 'lead-left') {
        if (others.length) {
          panesHtml = renderPane(lead, { lead: true })
            + '<div class="team-splitter team-splitter-v" data-team-resize="lead-left" title="Drag to resize the lead pane and agent column"></div>'
            + `<div class="team-side-col">${others.map((m) => renderPane(m)).join('')}</div>`;
        } else {
          els.teamPanes.classList.add('lead-solo');
          panesHtml = renderPane(lead, { lead: true });
        }
      } else if (others.length) {
        panesHtml = renderPane(lead, { lead: true })
          + '<div class="team-splitter team-splitter-h" data-team-resize="lead-top" title="Drag to resize the lead pane and agent row"></div>'
          + `<div class="team-top-strip">${others.map((m) => renderPane(m)).join('')}</div>`;
      } else {
        els.teamPanes.classList.add('lead-solo');
        panesHtml = renderPane(lead, { lead: true });
      }
    } else {
      panesHtml = visible.map((m) => renderPane(m)).join('');
    }
    els.teamPanes.innerHTML = panesHtml;
    updateAllTeamPaneBodies(visible);
    applyTeamPaneScroll(chat.team_id);
    requestAnimationFrame(() => {
      if (!els.teamPanes.querySelector('[data-team-pane]')) return;
      applyTeamPaneScroll(chat.team_id);
    });
  }

  function customGridBoxFor(cells, id) {
    let box = null;
    for (let r = 0; r < cells.length; r += 1) {
      for (let c = 0; c < (cells[r]?.length || 0); c += 1) {
        if (cells[r][c] !== id) continue;
        if (!box) box = { r1: r, c1: c, r2: r, c2: c };
        else {
          box.r1 = Math.min(box.r1, r);
          box.c1 = Math.min(box.c1, c);
          box.r2 = Math.max(box.r2, r);
          box.c2 = Math.max(box.c2, c);
        }
      }
    }
    return box;
  }

  function mountCustomGridSplitters(chat, custom) {
    const wrap = els.teamPanes.querySelector('.custom-grid-wrap');
    if (!wrap) return;
    for (let i = 1; i < custom.cols; i += 1) {
      const handle = document.createElement('div');
      handle.className = 'custom-track-splitter vertical';
      handle.dataset.customSplit = 'col';
      handle.dataset.index = String(i);
      handle.title = 'Drag to resize these grid columns';
      wrap.appendChild(handle);
    }
    for (let i = 1; i < custom.rows; i += 1) {
      const handle = document.createElement('div');
      handle.className = 'custom-track-splitter horizontal';
      handle.dataset.customSplit = 'row';
      handle.dataset.index = String(i);
      handle.title = 'Drag to resize these grid rows';
      wrap.appendChild(handle);
    }
    positionCustomGridSplitters(custom);
  }

  function positionCustomGridSplitters(customOverride) {
    const wrap = els.teamPanes.querySelector('.custom-grid-wrap');
    const stage = wrap?.querySelector('.custom-grid-stage');
    if (!wrap || !stage) return;
    const chat = selectedChat();
    if (!chat?.team_id) return;
    const custom = customOverride || teamLayout(chat.team_id, teamMembersFor(chat)).custom;
    const width = stage.clientWidth;
    const height = stage.clientHeight;
    const colGaps = CUSTOM_GRID_GAP * Math.max(0, custom.cols - 1);
    const rowGaps = CUSTOM_GRID_GAP * Math.max(0, custom.rows - 1);
    const usableW = Math.max(0, width - colGaps);
    const usableH = Math.max(0, height - rowGaps);
    const totalC = custom.colSizes.reduce((a, b) => a + b, 0) || 1;
    const totalR = custom.rowSizes.reduce((a, b) => a + b, 0) || 1;
    let acc = 0;
    for (let i = 1; i < custom.cols; i += 1) {
      acc += (custom.colSizes[i - 1] / totalC) * usableW;
      const x = acc + CUSTOM_GRID_GAP * (i - 1) + CUSTOM_GRID_GAP / 2;
      const el = wrap.querySelector(`.custom-track-splitter[data-custom-split="col"][data-index="${i}"]`);
      if (el) el.style.left = `${x}px`;
    }
    let accR = 0;
    for (let i = 1; i < custom.rows; i += 1) {
      accR += (custom.rowSizes[i - 1] / totalR) * usableH;
      const y = accR + CUSTOM_GRID_GAP * (i - 1) + CUSTOM_GRID_GAP / 2;
      const el = wrap.querySelector(`.custom-track-splitter[data-custom-split="row"][data-index="${i}"]`);
      if (el) el.style.top = `${y}px`;
    }
  }

  function beginCustomSplitterDrag(event, splitter) {
    const chat = selectedChat();
    if (!chat?.team_id) return;
    event.preventDefault();
    event.stopPropagation();
    const layout = teamLayout(chat.team_id, teamMembersFor(chat));
    const custom = layout.custom;
    const kind = splitter.dataset.customSplit;
    const index = Number.parseInt(splitter.dataset.index, 10);
    const stage = els.teamPanes.querySelector('.custom-grid-stage');
    if (!stage || !Number.isFinite(index) || index < 1) return;
    const rect = stage.getBoundingClientRect();
    const isCol = kind === 'col';
    const sizes = isCol ? custom.colSizes : custom.rowSizes;
    const count = isCol ? custom.cols : custom.rows;
    const usable = isCol
      ? rect.width - CUSTOM_GRID_GAP * Math.max(0, count - 1)
      : rect.height - CUSTOM_GRID_GAP * Math.max(0, count - 1);
    const total = sizes.reduce((a, b) => a + b, 0) || 1;
    if (usable <= 0) return;
    const startPos = isCol ? event.clientX : event.clientY;
    const startSizes = sizes.slice();
    const minSize = 0.25;
    layoutResizeActive = true;
    document.body.classList.add('resizing-layout');
    const move = (ev) => {
      const delta = (isCol ? ev.clientX : ev.clientY) - startPos;
      const dfr = delta / (usable / total);
      let a = startSizes[index - 1] + dfr;
      let b = startSizes[index] - dfr;
      if (a < minSize) { b += a - minSize; a = minSize; }
      if (b < minSize) { a += b - minSize; b = minSize; }
      sizes[index - 1] = Math.max(minSize, a);
      sizes[index] = Math.max(minSize, b);
      const template = sizes.map((v) => `minmax(0, ${v.toFixed(3)}fr)`).join(' ');
      if (isCol) stage.style.gridTemplateColumns = template;
      else stage.style.gridTemplateRows = template;
      positionCustomGridSplitters(custom);
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      layoutResizeActive = false;
      document.body.classList.remove('resizing-layout');
      saveTeamLayout(chat.team_id, layout);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
  }

  function beginLeadSplitterDrag(event, kind) {
    const chat = selectedChat();
    if (!chat?.team_id) return;
    event.preventDefault();
    event.stopPropagation();
    const layout = teamLayout(chat.team_id, teamMembersFor(chat));
    const rect = els.teamPanes.getBoundingClientRect();
    const isCol = kind === 'lead-left';
    const total = isCol ? rect.width : rect.height;
    if (total <= 0) return;
    const key = isCol ? 'leadLeft' : 'leadTop';
    const startRatio = clampNumber(layout.sizes[key], 0.22, 0.82, isCol ? 0.64 : 0.56);
    const startPos = isCol ? event.clientX : event.clientY;
    layoutResizeActive = true;
    document.body.classList.add('resizing-layout');
    const move = (ev) => {
      const delta = ((isCol ? ev.clientX : ev.clientY) - startPos) / total;
      const ratio = clampNumber(startRatio + delta, 0.22, 0.82, startRatio);
      layout.sizes[key] = ratio;
      els.teamPanes.style.setProperty(isCol ? '--lead-left-size' : '--lead-top-size', `${(ratio * 100).toFixed(2)}%`);
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      layoutResizeActive = false;
      document.body.classList.remove('resizing-layout');
      saveTeamLayout(chat.team_id, layout);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
  }

  function beginPaneResizeDrag(event, handle) {
    const chat = selectedChat();
    if (!chat?.team_id) return;
    event.preventDefault();
    event.stopPropagation();
    const id = handle.getAttribute('data-team-resize-pane');
    const pane = handle.closest('[data-team-pane]');
    if (!id || !pane) return;
    const layout = teamLayout(chat.team_id, teamMembersFor(chat));
    const arrangement = layout.arrangement;
    if (arrangement !== 'grid' && arrangement !== 'stack') return;
    const rect = pane.getBoundingClientRect();
    const startX = event.clientX;
    const startY = event.clientY;
    layoutResizeActive = true;
    document.body.classList.add('resizing-layout');
    const computedCols = getComputedStyle(els.teamPanes).gridTemplateColumns
      .split(' ')
      .filter((part) => part && part !== 'none').length || 1;
    const startSpan = layout.sizes.gridSpans[id]?.cols || 1;
    const startHeight = arrangement === 'stack'
      ? (layout.sizes.stackHeights[id] || rect.height)
      : (layout.sizes.gridHeights[id] || rect.height);
    const containerWidth = els.teamPanes.clientWidth - 32;
    const colWidth = Math.max(120, (containerWidth - (computedCols - 1) * 12) / computedCols);
    const move = (ev) => {
      const dy = ev.clientY - startY;
      const height = clampNumber(startHeight + dy, 150, 1600, startHeight);
      if (arrangement === 'stack') {
        layout.sizes.stackHeights[id] = height;
        pane.style.height = `${height}px`;
        pane.style.minHeight = '120px';
        pane.style.maxHeight = 'none';
      } else {
        const dx = ev.clientX - startX;
        const deltaCols = Math.round(dx / colWidth);
        const cols = Math.round(clampNumber(startSpan + deltaCols, 1, computedCols, startSpan));
        layout.sizes.gridSpans[id] = { ...(layout.sizes.gridSpans[id] || {}), cols, rows: layout.sizes.gridSpans[id]?.rows || 1 };
        layout.sizes.gridHeights[id] = height;
        pane.style.gridColumn = `span ${cols}`;
        pane.style.height = `${height}px`;
        pane.style.minHeight = '120px';
        pane.style.maxHeight = 'none';
      }
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      layoutResizeActive = false;
      document.body.classList.remove('resizing-layout');
      saveTeamLayout(chat.team_id, layout);
      const current = selectedChat();
      if (current?.team_id === chat.team_id) renderTeamView(current);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
  }

  // ---------- Custom grid editor modal ----------
  function resizeCustomGridDraft(rows, cols) {
    if (!customGridDraft) return;
    const nextRows = Math.round(clampNumber(rows, 1, 6, customGridDraft.rows));
    const nextCols = Math.round(clampNumber(cols, 1, 6, customGridDraft.cols));
    const cells = Array.from({ length: nextRows }, (_, r) => Array.from({ length: nextCols }, (_, c) => (
      customGridDraft.cells[r]?.[c] || null
    )));
    const colSizes = Array.from({ length: nextCols }, (_, i) => Number(customGridDraft.colSizes?.[i]) || 1);
    const rowSizes = Array.from({ length: nextRows }, (_, i) => Number(customGridDraft.rowSizes?.[i]) || 1);
    customGridDraft.rows = nextRows;
    customGridDraft.cols = nextCols;
    customGridDraft.cells = cells;
    customGridDraft.colSizes = colSizes;
    customGridDraft.rowSizes = rowSizes;
  }

  function openCustomGridModal(chat) {
    if (!chat?.team_id) return;
    const members = orderedTeamMembers(chat);
    const layout = teamLayout(chat.team_id, members);
    customGridDraft = {
      teamId: chat.team_id,
      members,
      rows: layout.custom.rows,
      cols: layout.custom.cols,
      cells: layout.custom.cells.map((row) => row.slice()),
      colSizes: layout.custom.colSizes.slice(),
      rowSizes: layout.custom.rowSizes.slice(),
      selected: members.find((m) => m.id === chat.id)?.id || members[0]?.id || null,
      eraser: false,
    };
    renderCustomGridModal();
    openModal(els.customGridModal);
  }

  function renderCustomGridModal() {
    if (!customGridDraft) return;
    els.cgCols.value = String(customGridDraft.cols);
    els.cgRows.value = String(customGridDraft.rows);
    els.cgPalette.innerHTML = customGridDraft.members.map((m) => (
      `<button type="button" class="cg-palette-btn ${customGridDraft.selected === m.id && !customGridDraft.eraser ? 'active' : ''}" data-cg-pick="${escapeHtml(m.id)}" title="Paint spots for ${escapeHtml(m.title)}">
        ${avatarHtmlForChat(m, { tag: 'span', small: true, dot: false })}
        <span>${escapeHtml(m.title)}</span>
      </button>`
    )).join('') + `<button type="button" class="cg-palette-btn cg-erase-btn ${customGridDraft.eraser ? 'active' : ''}" data-cg-pick="__erase__" title="Clear all spots owned by a pane">🧽 Clear pane</button>`;
    renderCustomGridBoard();
  }

  function renderCustomGridBoard() {
    if (!customGridDraft) return;
    const draft = customGridDraft;
    const byId = new Map(draft.members.map((m) => [m.id, m]));
    els.cgBoard.style.gridTemplateColumns = `repeat(${draft.cols}, minmax(0, 1fr))`;
    const chunks = [];
    for (let r = 0; r < draft.rows; r += 1) {
      for (let c = 0; c < draft.cols; c += 1) {
        const id = draft.cells[r]?.[c] || null;
        const member = id ? byId.get(id) : null;
        chunks.push(`<button type="button" class="cg-cell ${member ? 'assigned' : ''}" data-cg-r="${r}" data-cg-c="${c}" title="${member ? escapeHtml(member.title) : 'Empty spot'}">
          ${member ? `${avatarHtmlForChat(member, { tag: 'span', small: true, dot: false })}<span class="cg-cell-name">${escapeHtml(member.title)}</span>` : '<span class="cg-cell-empty">＋</span>'}
        </button>`);
      }
    }
    els.cgBoard.innerHTML = chunks.join('');
    const assignedPanes = new Set(draft.cells.flat().filter(Boolean));
    const unplaced = draft.members.filter((m) => !assignedPanes.has(m.id));
    const spots = draft.cells.flat().filter(Boolean).length;
    const totalSpots = draft.rows * draft.cols;
    els.cgStatus.textContent = `${assignedPanes.size}/${draft.members.length} panes placed · ${spots}/${totalSpots} spots assigned${unplaced.length ? ` · unplaced: ${unplaced.map((m) => m.title).join(', ')}` : ''}`;
  }

  function clearCustomPaneCells(cells, id) {
    for (const row of cells) {
      for (let c = 0; c < row.length; c += 1) {
        if (row[c] === id) row[c] = null;
      }
    }
  }

  function claimCustomPaneCell(cells, id, r, c) {
    let box = customGridBoxFor(cells, id);
    if (!box) box = { r1: r, c1: c, r2: r, c2: c };
    else {
      box.r1 = Math.min(box.r1, r);
      box.c1 = Math.min(box.c1, c);
      box.r2 = Math.max(box.r2, r);
      box.c2 = Math.max(box.c2, c);
    }
    const others = new Set();
    for (let rr = box.r1; rr <= box.r2; rr += 1) {
      for (let cc = box.c1; cc <= box.c2; cc += 1) {
        const owner = cells[rr]?.[cc];
        if (owner && owner !== id) others.add(owner);
      }
    }
    for (const other of others) {
      const keep = [];
      for (let rr = 0; rr < cells.length; rr += 1) {
        for (let cc = 0; cc < (cells[rr]?.length || 0); cc += 1) {
          if (cells[rr][cc] !== other) continue;
          const inside = rr >= box.r1 && rr <= box.r2 && cc >= box.c1 && cc <= box.c2;
          if (inside) cells[rr][cc] = null;
          else keep.push([rr, cc]);
        }
      }
      const remainingBox = customGridBoxFor(cells, other);
      const area = remainingBox ? (remainingBox.r2 - remainingBox.r1 + 1) * (remainingBox.c2 - remainingBox.c1 + 1) : 0;
      if (!remainingBox || keep.length !== area) clearCustomPaneCells(cells, other);
    }
    for (let rr = box.r1; rr <= box.r2; rr += 1) {
      for (let cc = box.c1; cc <= box.c2; cc += 1) {
        cells[rr][cc] = id;
      }
    }
  }

  function paintCustomGridCell(r, c) {
    const draft = customGridDraft;
    if (!draft || !draft.cells[r] || c < 0 || c >= draft.cols) return;
    const current = draft.cells[r][c];
    if (draft.eraser) {
      if (!current) return;
      clearCustomPaneCells(draft.cells, current);
    } else {
      const id = draft.selected;
      if (!id || current === id) return;
      claimCustomPaneCell(draft.cells, id, r, c);
    }
    renderCustomGridBoard();
  }

  function autoPlaceCustomDraft() {
    const draft = customGridDraft;
    if (!draft) return;
    draft.cells = Array.from({ length: draft.rows }, () => Array(draft.cols).fill(null));
    let neededRows = Math.max(draft.rows, Math.ceil(draft.members.length / draft.cols));
    if (neededRows > draft.rows) {
      resizeCustomGridDraft(Math.min(6, neededRows), draft.cols);
    }
    const d = customGridDraft;
    let idx = 0;
    for (let r = 0; r < d.rows && idx < d.members.length; r += 1) {
      for (let c = 0; c < d.cols && idx < d.members.length; c += 1) {
        d.cells[r][c] = d.members[idx].id;
        idx += 1;
      }
    }
    renderCustomGridModal();
  }

  function applyCustomGridDraft() {
    const draft = customGridDraft;
    if (!draft) return;
    const chat = state.chats.find((c) => c.team_id === draft.teamId);
    if (!chat) { closeModal(els.customGridModal); return; }
    const members = orderedTeamMembers(chat);
    // Make sure every current member can be placed; grow rows if needed.
    const placedBefore = new Set(draft.cells.flat().filter(Boolean));
    const missing = members.filter((m) => !placedBefore.has(m.id));
    let emptyCount = draft.cells.flat().filter((id) => !id).length;
    if (missing.length > emptyCount) {
      const neededRows = Math.min(6, Math.max(draft.rows, Math.ceil((draft.rows * draft.cols + missing.length - emptyCount) / draft.cols)));
      if (neededRows > draft.rows) {
        resizeCustomGridDraft(neededRows, draft.cols);
        emptyCount = customGridDraft.cells.flat().filter((id) => !id).length;
      }
    }
    const d = customGridDraft;
    for (const member of members) {
      if (d.cells.flat().includes(member.id)) continue;
      let placed = false;
      for (let r = 0; r < d.rows && !placed; r += 1) {
        for (let c = 0; c < d.cols; c += 1) {
          if (!d.cells[r][c]) { d.cells[r][c] = member.id; placed = true; break; }
        }
      }
      if (!placed) {
        toast(`The grid is too small for every agent. Increase rows or columns for ${member.title}.`, 'error');
        return;
      }
    }
    // Normalize every pane into a clean rectangle (resolves stray painted holes).
    const memberIds = new Set(members.map((m) => m.id));
    const cells = Array.from({ length: d.rows }, () => Array(d.cols).fill(null));
    for (const member of members) {
      const box = customGridBoxFor(d.cells, member.id);
      if (!box) continue;
      // Only claim cells if the pane's box does not overlap a previously claimed pane.
      const claimed = [];
      let conflict = false;
      for (let r = box.r1; r <= box.r2 && !conflict; r += 1) {
        for (let c = box.c1; c <= box.c2; c += 1) {
          if (cells[r][c] && cells[r][c] !== member.id) { conflict = true; break; }
          claimed.push([r, c]);
        }
      }
      if (conflict) continue;
      for (const [r, c] of claimed) cells[r][c] = member.id;
    }
    const layout = teamLayout(draft.teamId, members);
    layout.arrangement = 'custom';
    layout.maximized = null;
    layout.birds = false;
    layout.custom = {
      rows: d.rows,
      cols: d.cols,
      cells: cells.map((row) => row.map((id) => (memberIds.has(id) ? id : null))),
      colSizes: d.colSizes.slice(0, d.cols),
      rowSizes: d.rowSizes.slice(0, d.rows),
    };
    saveTeamLayout(draft.teamId, layout);
    closeModal(els.customGridModal);
    const current = selectedChat();
    if (current?.team_id === draft.teamId) renderTeamView(current);
    toast('Custom grid layout applied', 'success');
    customGridDraft = null;
  }

  // ---------- Birds View ----------
  function teamBirdState(teamId) {
    let st = birdsStateByTeam.get(teamId);
    if (!st) {
      st = {
        seen: new Map(),
        edgeCounts: new Map(),
        activePulses: new Map(),
      };
      birdsStateByTeam.set(teamId, st);
    }
    return st;
  }

  function parseTeamMessageSender(msg) {
    if (!msg || msg.role !== 'user') return null;
    const text = typeof msg.text === 'string' ? msg.text : '';
    const match = text.match(/^\[Team message from ([^\]\n]+)\]/);
    return match ? match[1].trim() : null;
  }

  function stableMessageKey(msg, index) {
    if (msg?.id != null) return String(msg.id);
    return `${msg?.role || ''}:${msg?.ts || ''}:${index}:${String(msg?.text || '').slice(0, 32)}`;
  }

  function trackTeamMessages(teamChat, member, messages, fromIndex = 0) {
    const st = teamBirdState(teamChat.team_id);
    const isBaseline = !st.seen.has(member.id);
    const seen = st.seen.get(member.id) || new Set();
    const members = teamMembersFor(teamChat);
    const lead = members.find((m) => m.team_role === 'master') || members[0] || null;
    const pulses = [];
    if (lead) {
      const start = isBaseline ? 0 : Math.max(0, fromIndex);
      for (let index = start; index < messages.length; index += 1) {
        const msg = messages[index];
        const key = stableMessageKey(msg, index);
        if (seen.has(key)) continue;
        seen.add(key);
        const senderName = parseTeamMessageSender(msg);
        if (!senderName) continue;
        const sender = members.find((m) => (m.agent_name || '').toLowerCase() === senderName.toLowerCase())
          || members.find((m) => (m.title || '').toLowerCase() === senderName.toLowerCase())
          || members.find((m) => m.id === senderName);
        if (!sender || sender.id === member.id) continue;
        let otherId = null;
        let reverse = false;
        if (sender.id === lead.id && member.id !== lead.id) {
          otherId = member.id;
          reverse = false;
        } else if (member.id === lead.id && sender.id !== lead.id) {
          otherId = sender.id;
          reverse = true;
        } else {
          continue;
        }
        const edgeKey = `${lead.id}::${otherId}`;
        const count = (st.edgeCounts.get(edgeKey) || 0) + 1;
        st.edgeCounts.set(edgeKey, count);
        if (!isBaseline) {
          const intensity = Math.min(1, 0.34 + 0.66 * (1 - Math.exp(-count / 4.5)));
          const pulse = { edgeKey, count, intensity, reverse, until: performance.now() + 1600 };
          st.activePulses.set(edgeKey, pulse);
          pulses.push(pulse);
        }
      }
    }
    st.seen.set(member.id, seen);
    return pulses;
  }

  function hashHue(value) {
    let hash = 0;
    const str = String(value || '');
    for (let i = 0; i < str.length; i += 1) hash = ((hash << 5) - hash + str.charCodeAt(i)) >>> 0;
    return hash % 360;
  }

  function renderBirdsView(chat, members, layout, visible) {
    const leadId = teamLeadId(visible, members);
    const lead = visible.find((m) => m.id === leadId) || visible[0];
    const others = visible.filter((m) => m.id !== lead.id);
    const signature = JSON.stringify({
      teamId: chat.team_id,
      leadId: lead.id,
      visible: visible.map((m) => {
        const msgs = teamMessages.get(m.id) || [];
        const last = msgs[msgs.length - 1];
        return [
          m.id,
          m.title,
          m.status,
          m.status_label,
          msgs.length,
          last?.id,
          last?.stop_reason || '',
          last?.error_message || '',
          last?.tool_calls?.length || 0,
        ];
      }),
      selected: chat.id,
    });
    if (els.birdsView.dataset.signature === signature) {
      const st = teamBirdState(chat.team_id);
      if (st.activePulses.size) applyActiveBirdPulses(chat.team_id);
      return;
    }
    els.birdsView.dataset.signature = signature;
    const positions = new Map([[lead.id, { x: 50, y: 50 }]]);
    const placeRing = (list, rx, ry, offset) => {
      list.forEach((m, i) => {
        const angle = -Math.PI / 2 + (i / Math.max(1, list.length)) * Math.PI * 2 + offset;
        positions.set(m.id, {
          x: clampNumber(50 + Math.cos(angle) * rx, 9, 91, 50),
          y: clampNumber(50 + Math.sin(angle) * ry, 11, 89, 50),
        });
      });
    };
    if (others.length <= 8) {
      placeRing(others, 35, 32, 0);
    } else {
      placeRing(others.slice(0, 6), 23, 21, -Math.PI / 2);
      placeRing(others.slice(6), 38, 35, 0);
    }
    const st = teamBirdState(chat.team_id);
    const edgeCountFor = (agentId) => st.edgeCounts.get(`${lead.id}::${agentId}`) || 0;
    const strengthFor = (count) => (count ? Math.min(1, 0.22 + 0.78 * (1 - Math.exp(-count / 5))) : 0.06);
    const edgesHtml = others.map((m) => {
      const edgeKey = `${lead.id}::${m.id}`;
      const count = edgeCountFor(m.id);
      const strength = strengthFor(count);
      const width = (1.1 + strength * 1.8).toFixed(2);
      const opacity = (0.12 + strength * 0.30).toFixed(2);
      return `<g class="bird-edge" data-edge="${escapeHtml(edgeKey)}" style="--edge-width:${width}px;--edge-opacity:${opacity}">
        <path class="bird-edge-base" d=""></path>
        <path class="bird-edge-glow" d=""></path>
        <path class="bird-edge-light" d="" pathLength="1"></path>
      </g>`;
    }).join('');
    const nodesHtml = visible.map((m) => {
      const pos = positions.get(m.id) || { x: 50, y: 50 };
      const status = m.status || 'unknown';
      const messages = teamMessages.get(m.id) || [];
      const miniSource = messages.slice(-3);
      const miniHtml = buildMessagesHtml(m, miniSource, { compact: true })
        || `<div class="team-pane-empty">${m.status === 'starting' ? 'Starting…' : 'No messages yet.'}</div>`;
      const classes = ['bird-node'];
      if (m.id === lead.id) classes.push('lead');
      if (status === 'done') classes.push('finished');
      if (status === 'blocked' || status === 'exited' || m.limit_hit) classes.push('attention');
      if (status === 'working' || status === 'starting') classes.push('working');
      if (m.id === chat.id) classes.push('selected');
      const isLead = m.id === lead.id;
      const count = isLead
        ? [...st.edgeCounts.values()].reduce((a, b) => a + b, 0)
        : edgeCountFor(m.id);
      return `<div class="${classes.join(' ')}" role="button" tabindex="0" data-bird-node="${escapeHtml(m.id)}" style="left:${pos.x.toFixed(2)}%;top:${pos.y.toFixed(2)}%;--bird-hue:${hashHue(m.id)}" title="Open ${escapeHtml(m.title)}">
        <div class="bird-node-head">
          ${avatarHtmlForChat(m, { tag: 'span', small: true })}
          <span class="bird-node-name">${escapeHtml(m.title)}</span>
          <span class="bird-status ${escapeHtml(status)}">${escapeHtml(statusText(m))}</span>
        </div>
        <div class="bird-mini-body"><div class="bird-mini-scale">${miniHtml}</div></div>
        <div class="bird-node-foot">
          <span>${isLead ? 'LEAD' : 'agent'}${m.id === chat.id ? ' · selected' : ''}</span>
          <span>${count ? `${count} msg${count === 1 ? '' : 's'}` : 'no messages'}</span>
        </div>
      </div>`;
    }).join('');
    const doneCount = visible.filter((m) => m.status === 'done').length;
    const attentionCount = visible.filter((m) => m.status === 'blocked' || m.status === 'exited' || m.limit_hit).length;
    const workingCount = visible.filter((m) => m.status === 'working' || m.status === 'starting').length;
    els.birdsView.innerHTML = `
      <div class="bird-graph">
        <div class="bird-hud">
          <span class="bird-hud-title">🕊 Birds View</span>
          <span class="bird-hud-chip">${visible.length} pane${visible.length === 1 ? '' : 's'}</span>
          ${workingCount ? `<span class="bird-hud-chip working">${workingCount} working</span>` : ''}
          ${attentionCount ? `<span class="bird-hud-chip attention">${attentionCount} need attention</span>` : ''}
          ${doneCount ? `<span class="bird-hud-chip finished">${doneCount} finished</span>` : ''}
          <span class="bird-hud-hint">click a bird to open its pane</span>
        </div>
        <svg class="bird-svg" aria-hidden="true"><g class="bird-edges">${edgesHtml}</g></svg>
        <div class="bird-nodes">${nodesHtml}</div>
      </div>`;
    requestAnimationFrame(() => {
      if (selectedChat()?.team_id !== chat.team_id) return;
      drawBirdEdges(chat.team_id);
      applyActiveBirdPulses(chat.team_id);
    });
  }

  function drawBirdEdges(teamId) {
    const graph = els.birdsView.querySelector('.bird-graph');
    if (!graph) return;
    const svg = graph.querySelector('.bird-svg');
    if (!svg) return;
    const rect = graph.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    svg.setAttribute('viewBox', `0 0 ${rect.width} ${rect.height}`);
    const centers = new Map();
    graph.querySelectorAll('[data-bird-node]').forEach((el) => {
      const r = el.getBoundingClientRect();
      centers.set(el.getAttribute('data-bird-node'), {
        x: r.left + r.width / 2 - rect.left,
        y: r.top + r.height / 2 - rect.top,
      });
    });
    const leadEl = graph.querySelector('.bird-node.lead');
    const lead = leadEl ? centers.get(leadEl.getAttribute('data-bird-node')) : null;
    if (!lead) return;
    graph.querySelectorAll('.bird-edge').forEach((group) => {
      const edgeKey = group.getAttribute('data-edge') || '';
      const parts = edgeKey.split('::');
      const otherId = parts[1];
      const target = centers.get(otherId);
      if (!target) return;
      const dx = target.x - lead.x;
      const dy = target.y - lead.y;
      const len = Math.hypot(dx, dy) || 1;
      const nx = -dy / len;
      const ny = dx / len;
      const off = Math.min(110, Math.max(22, len * 0.16));
      const c1x = lead.x + dx * 0.32 + nx * off;
      const c1y = lead.y + dy * 0.32 + ny * off;
      const c2x = lead.x + dx * 0.68 + nx * off;
      const c2y = lead.y + dy * 0.68 + ny * off;
      const d = `M ${lead.x.toFixed(1)} ${lead.y.toFixed(1)} C ${c1x.toFixed(1)} ${c1y.toFixed(1)} ${c2x.toFixed(1)} ${c2y.toFixed(1)} ${target.x.toFixed(1)} ${target.y.toFixed(1)}`;
      group.querySelectorAll('path').forEach((path) => path.setAttribute('d', d));
    });
  }

  function applyBirdPulseToGroup(group, pulse) {
    group.classList.remove('pulse', 'pulse-reverse');
    // Force a reflow so the glow animation restarts on repeated messages.
    void group.getBoundingClientRect();
    const intensity = clampNumber(pulse.intensity, 0.3, 1, 0.8);
    group.style.setProperty('--pulse-opacity', (0.45 + intensity * 0.55).toFixed(2));
    group.style.setProperty('--pulse-width', `${(5 + intensity * 11).toFixed(1)}px`);
    group.style.setProperty('--pulse-soft-width', `${(11 + intensity * 20).toFixed(1)}px`);
    group.classList.toggle('pulse-reverse', Boolean(pulse.reverse));
    group.classList.add('pulse');
    clearTimeout(group._birdPulseTimer);
    group._birdPulseTimer = setTimeout(() => {
      group.classList.remove('pulse', 'pulse-reverse');
    }, 1600);
  }

  function applyActiveBirdPulses(teamId) {
    const st = teamBirdState(teamId);
    const now = performance.now();
    const groups = [...els.birdsView.querySelectorAll('.bird-edge')];
    for (const [edgeKey, pulse] of [...st.activePulses.entries()]) {
      if (pulse.until <= now) {
        st.activePulses.delete(edgeKey);
        continue;
      }
      const group = groups.find((g) => g.getAttribute('data-edge') === edgeKey);
      if (group) applyBirdPulseToGroup(group, pulse);
    }
  }

  async function fetchChatMessages(chatId, existing, opts = {}) {
    const offset = opts.forceFull || !existing.length ? 0 : existing.length - 1;
    const query = offset ? `?offset=${offset}` : '';
    const data = await api(`/api/chats/${encodeURIComponent(chatId)}/messages${query}`);
    const incoming = data.messages || [];
    const revision = data.message_revision || null;
    if (!offset) return { messages: incoming, revision };
    const total = Number.isFinite(data.message_count) ? data.message_count : offset + incoming.length;
    const idMismatch = existing[offset] && incoming[0] && existing[offset].id !== incoming[0].id;
    if (!opts.noRetry && (total < existing.length || idMismatch || (!incoming.length && total > offset))) {
      return fetchChatMessages(chatId, existing, { forceFull: true, noRetry: true });
    }
    return { messages: existing.slice(0, offset).concat(incoming), revision };
  }

  async function refreshTeamMessages(teamChat) {
    if (!teamChat?.team_id) return;
    const tasks = [];
    for (const member of teamMembersFor(teamChat)) {
      if (teamLoading.has(member.id)) continue;
      if (teamRevisions.get(member.id) === member.message_revision) continue;
      teamLoading.add(member.id);
      const expectedRevision = member.message_revision;
      const existing = teamMessages.get(member.id) || [];
      tasks.push(
        fetchChatMessages(member.id, existing)
          .then((res) => {
            const messages = res.messages;
            teamMessages.set(member.id, messages);
            teamRevisions.set(member.id, expectedRevision);
            const st = teamBirdState(teamChat.team_id);
            const fromIndex = st.seen.has(member.id) && existing.length > 1 ? existing.length - 1 : 0;
            trackTeamMessages(teamChat, member, messages, fromIndex);
          })
          .catch(() => {})
          .finally(() => {
            teamLoading.delete(member.id);
          })
      );
    }
    if (!tasks.length) return;
    await Promise.all(tasks);
    const current = selectedChat();
    if (current && current.team_id === teamChat.team_id) {
      renderTeamView(current);
    }
  }

  async function loadMessages(chatId, opts = {}) {
    const chat = state.chats.find((c) => c.id === chatId);
    if (!chat) return;
    const existing = selectedId === chatId ? selectedMessages : [];
    const seq = ++soloLoadSeq;
    try {
      const res = await fetchChatMessages(chatId, existing, opts);
      if (selectedId !== chatId || seq !== soloLoadSeq) return;
      selectedMessages = res.messages;
      currentMessagesRevision = chat.message_revision;
      lastFetchedRevision[chatId] = currentMessagesRevision;
      const changed = renderMessages();
      if (changed && messagesFollowing) {
        requestAnimationFrame(() => {
          if (messagesFollowing && selectedId === chatId) scrollMessagesToBottom();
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
    if (document.hidden) return;
    if (chat.status !== 'working' && chat.status !== 'starting' && chat.status !== 'blocked') {
      stopTerminalPolling();
      return;
    }
    try {
      const data = await api(`/api/chats/${encodeURIComponent(chat.id)}/terminal?lines=45`);
      if (selectedId !== chat.id) return;
      els.livePanel.classList.remove('hidden');
      const title = chat.status === 'blocked'
        ? 'Terminal · waiting for input'
        : chat.status === 'starting'
          ? 'Starting agent in terminal…'
          : 'Live terminal output';
      if (els.liveTitle.textContent !== title) els.liveTitle.textContent = title;
      const text = (data.text || '').trimEnd();
      const nextText = text || '(no terminal output yet)';
      if (els.liveText.textContent !== nextText) {
        const wasNearBottom = els.liveText.scrollHeight - els.liveText.scrollTop - els.liveText.clientHeight < 50;
        els.liveText.textContent = nextText;
        if (wasNearBottom) els.liveText.scrollTop = els.liveText.scrollHeight;
      }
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
    if (chat.limit_hit) {
      toast(limitHitText(chat.limit_hit), 'error');
      return;
    }
    const body = String(text ?? '').trim();
    const attachments = pendingAttachments.slice();
    if (!body && !attachments.length) return;
    if (!state.connected) {
      toast('Roost is not connected', 'error');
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
      resetMessageHistoryNavigation();
      clearPendingAttachments();
      autoGrowTextarea();
      messagesFollowing = true;
      setTimeout(() => refreshSelectedMessages(chat.id), 250);
      setTimeout(() => refreshSelectedMessages(chat.id), 900);
    } catch (err) {
      if (err.code === 'agent_blocked') {
        toast('Agent is blocked waiting for input — use the quick keys or terminal.', 'error');
      } else {
        toast(err.message, 'error');
      }
    } finally {
      els.sendBtn.disabled = !state.connected || Boolean(selectedChat()?.limit_hit);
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
    if (chat.team_id) {
      const members = state.chats.filter((c) => c.team_id === chat.team_id);
      if (members.length > 1) {
        await removeTeamMember(chat.team_id, chat.id);
        return;
      }
    }
    if (!confirm(`Close "${chat.title}" and stop its agent pane?`)) return;
    try {
      await api(`/api/chats/${encodeURIComponent(chat.id)}`, { method: 'DELETE' });
      toast('Chat closed', 'success');
      selectedId = null;
      currentMessagesRevision = null;
      selectedMessages = [];
      localStorage.removeItem('stormo-selected');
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

  function resetMessageHistoryNavigation() {
    messageHistoryNav.chatId = null;
    messageHistoryNav.index = -1;
    messageHistoryNav.draft = '';
  }

  const ATTACHMENT_PROMPT_MARKER = '[Attached image(s) — use the read tool to view these local files:]';

  function userAuthoredMessageText(msg) {
    if (!msg || msg.role !== 'user') return '';
    let text = typeof msg.text === 'string' ? msg.text : '';
    text = text.replace(/<!--\s*(?:stormo|herdr-chat)-attachments:[^>]*-->/g, '');
    text = text.trim();
    if (!text) return '';
    // Synthetic user-role messages generated by the app: teammate messages and
    // automatic/manual resume prompts. They were not written by the user.
    if (text.startsWith('[Team message from ')) return '';
    if (text === 'Continue') return '';
    if (text.startsWith('[Stormo auto-resume]')) return '';
    if (text.startsWith('[Stormo recovery]')) {
      const marker = '\n\nUser message:\n';
      const idx = text.indexOf(marker);
      if (idx === -1) return '';
      text = text.slice(idx + marker.length).trim();
    }
    // The attachment prompt appends local file instructions; only the message
    // the user actually typed belongs in history.
    const attachmentIdx = text.indexOf(ATTACHMENT_PROMPT_MARKER);
    if (attachmentIdx !== -1) text = text.slice(0, attachmentIdx);
    return text.trim();
  }

  function messageHistoryForChat(chat) {
    if (!chat) return [];
    const source = isTeamView(chat) ? (teamMessages.get(chat.id) || []) : selectedMessages;
    const history = [];
    for (const msg of source) {
      const text = userAuthoredMessageText(msg);
      if (text) history.push(text);
    }
    return history;
  }

  function setComposerValue(value) {
    const el = els.messageInput;
    el.value = value;
    autoGrowTextarea();
    const end = value.length;
    el.setSelectionRange(end, end);
  }

  function navigateMessageHistory(event) {
    const chat = selectedChat();
    if (!chat) return;
    const input = els.messageInput;
    if (input.selectionStart !== input.selectionEnd) return;
    const nav = messageHistoryNav;
    if (nav.chatId !== chat.id) {
      nav.chatId = chat.id;
      nav.index = -1;
      nav.draft = '';
    }
    const history = messageHistoryForChat(chat);
    const value = input.value;
    const multiline = value.includes('\n');
    if (event.key === 'ArrowUp') {
      if (nav.index < 0 && multiline && input.selectionStart !== 0) return;
      if (!history.length) return;
      event.preventDefault();
      if (nav.index >= history.length) nav.index = history.length - 1;
      if (nav.index < 0) {
        nav.draft = value;
        nav.index = history.length - 1;
      } else if (nav.index > 0) {
        nav.index -= 1;
      }
      setComposerValue(history[nav.index]);
      return;
    }
    if (nav.index < 0) return;
    if (multiline && input.selectionStart !== value.length) return;
    event.preventDefault();
    if (nav.index < history.length - 1) {
      nav.index += 1;
      setComposerValue(history[nav.index]);
      return;
    }
    const draft = nav.draft;
    nav.index = -1;
    nav.draft = '';
    setComposerValue(draft);
  }

  // ---------- Session workspace files ----------
  function formatFileSize(bytes) {
    const n = Number(bytes || 0);
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(n < 10 * 1024 ? 1 : 0)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(n < 10 * 1024 * 1024 ? 1 : 0)} MB`;
    return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function fileIconFor(name) {
    const ext = String(name || '').toLowerCase().split('.').pop();
    if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'avif', 'svg'].includes(ext)) return '🖼';
    if (['md', 'txt', 'rst', 'log'].includes(ext)) return '📄';
    if (['json', 'yaml', 'yml', 'toml', 'xml', 'csv'].includes(ext)) return '🧾';
    if (['js', 'ts', 'jsx', 'tsx', 'rs', 'py', 'go', 'java', 'c', 'cpp', 'h', 'css', 'html', 'sh', 'tsx'].includes(ext)) return '💻';
    if (['zip', 'tar', 'gz', 'tgz', '7z'].includes(ext)) return '📦';
    return '📎';
  }

  function filesUrl(chatId, suffix, path) {
    const params = new URLSearchParams();
    if (path) params.set('path', path);
    const qs = params.toString();
    return `/api/chats/${encodeURIComponent(chatId)}/files${suffix}${qs ? `?${qs}` : ''}`;
  }

  function closeFilesDrawer() {
    if (!els.filesDrawer) return;
    els.filesDrawer.classList.add('hidden');
    els.filesDrawer.setAttribute('aria-hidden', 'true');
    filesChatId = null;
    filesPath = '';
    filesData = null;
    filesLoadSeq += 1;
  }

  function toggleFilesDrawer() {
    if (!els.filesDrawer || !els.filesBtn) return;
    if (!els.filesDrawer.classList.contains('hidden')) {
      closeFilesDrawer();
      return;
    }
    const chat = selectedChat();
    if (!chat) return;
    filesChatId = chat.id;
    filesPath = '';
    filesData = null;
    els.filesError.classList.add('hidden');
    els.filesRoot.textContent = chat.cwd || '';
    els.filesRoot.title = chat.cwd || '';
    els.filesBreadcrumb.innerHTML = '';
    els.filesFoot.textContent = '';
    els.filesList.innerHTML = '<div class="file-empty">Loading files…</div>';
    els.filesDrawer.classList.remove('hidden');
    els.filesDrawer.setAttribute('aria-hidden', 'false');
    loadChatFiles('');
  }

  async function loadChatFiles(path = '', opts = {}) {
    const chatId = filesChatId || selectedChat()?.id;
    if (!chatId) {
      closeFilesDrawer();
      return;
    }
    filesChatId = chatId;
    filesPath = path || '';
    const seq = ++filesLoadSeq;
    els.filesError.classList.add('hidden');
    if (!opts.quiet) els.filesList.innerHTML = '<div class="file-empty">Loading files…</div>';
    try {
      const data = await api(filesUrl(chatId, '', filesPath));
      if (seq !== filesLoadSeq) return;
      filesData = data;
      renderFilesDrawer();
    } catch (err) {
      if (seq !== filesLoadSeq) return;
      filesData = null;
      els.filesError.textContent = err.message || 'Could not load files';
      els.filesError.classList.remove('hidden');
      els.filesList.innerHTML = '';
      els.filesFoot.textContent = '';
    }
  }

  function triggerFilesArchive(path) {
    const chatId = filesChatId || selectedChat()?.id;
    if (!chatId) return;
    const a = document.createElement('a');
    a.href = filesUrl(chatId, '/archive', path || '');
    const folder = path ? String(path).split('/').filter(Boolean).pop() : '';
    a.download = `${folder || 'workspace-files'}.zip`;
    document.body.appendChild(a);
    a.click();
    a.remove();
  }

  async function openFilePreview(path, name) {
    const chatId = filesChatId || selectedChat()?.id;
    if (!chatId || !path) return;
    const seq = ++filePreviewSeq;
    const contentUrl = filesUrl(chatId, '/content', path);
    els.filePreviewTitle.textContent = name || path.split('/').pop() || 'Preview';
    els.filePreviewError.classList.add('hidden');
    els.filePreviewBody.innerHTML = '<div class="file-empty">Loading preview…</div>';
    els.filePreviewOpenLink.href = contentUrl;
    els.filePreviewDownloadLink.href = filesUrl(chatId, '/download', path);
    els.filePreviewDownloadLink.setAttribute('download', name || 'download');
    openModal(els.filePreviewModal);
    try {
      const res = await fetch(contentUrl, { cache: 'no-store' });
      if (seq !== filePreviewSeq) return;
      if (!res.ok) {
        const data = await res.json().catch(() => ({}));
        throw new Error(data.error?.message || `Could not load preview (${res.status})`);
      }
      const text = await res.text();
      if (seq !== filePreviewSeq) return;
      els.filePreviewBody.innerHTML = text.trim()
        ? renderMarkdown(text, chatId, { filePath: path })
        : '<div class="file-empty">This file is empty.</div>';
    } catch (err) {
      if (seq !== filePreviewSeq) return;
      els.filePreviewBody.innerHTML = '';
      els.filePreviewError.textContent = err.message || 'Could not load preview';
      els.filePreviewError.classList.remove('hidden');
    }
  }

  function renderFilesDrawer() {
    const data = filesData;
    if (!data) return;
    const chatId = filesChatId || selectedChat()?.id;
    els.filesRoot.textContent = data.root || '';
    els.filesRoot.title = data.root || '';

    const segments = String(data.path || '').split('/').filter(Boolean);
    const crumbs = [`<button type="button" data-files-dir="" title="Session workspace root">🏠 Root</button>`];
    let acc = '';
    segments.forEach((seg, idx) => {
      acc = acc ? `${acc}/${seg}` : seg;
      crumbs.push('<span class="crumb-sep">/</span>');
      if (idx === segments.length - 1) crumbs.push(`<span class="crumb-current">${escapeHtml(seg)}</span>`);
      else crumbs.push(`<button type="button" data-files-dir="${escapeHtml(acc)}">${escapeHtml(seg)}</button>`);
    });
    els.filesBreadcrumb.innerHTML = crumbs.join('');

    const rows = [];
    if (data.parent !== null && data.parent !== undefined) {
      rows.push(`<div class="file-row is-dir file-row-parent" role="listitem" tabindex="0" data-files-dir="${escapeHtml(data.parent)}" title="Parent folder">
        <span class="file-row-icon">⬆</span>
        <span class="file-row-name">..</span>
      </div>`);
    }
    for (const entry of data.entries || []) {
      const name = entry.name || '';
      const path = entry.path || '';
      if (entry.is_dir) {
        const modified = entry.modified_ms ? formatTime(entry.modified_ms) : '';
        rows.push(`<div class="file-row is-dir" role="listitem" tabindex="0" data-files-dir="${escapeHtml(path)}" title="${escapeHtml(path)}">
          <span class="file-row-icon">📁</span>
          <span class="file-row-name">${escapeHtml(name)}</span>
          <span class="file-row-meta">${escapeHtml(modified)}</span>
          <button type="button" class="btn ghost small file-row-download" data-files-zip="${escapeHtml(path)}" title="Download folder as .zip">⬇</button>
        </div>`);
      } else {
        const modified = entry.modified_ms ? formatTime(entry.modified_ms) : '';
        const meta = [formatFileSize(entry.size), modified].filter(Boolean).join(' · ');
        const contentUrl = filesUrl(chatId, '/content', path);
        const isMarkdown = /\.(md|markdown)$/i.test(name);
        const previewBtn = isMarkdown
          ? `<button type="button" class="btn ghost small file-row-download" data-files-preview="${escapeHtml(path)}" title="Preview rendered markdown">👁</button>`
          : '';
        rows.push(`<div class="file-row" role="listitem" title="${escapeHtml(path)}">
          <span class="file-row-icon">${fileIconFor(name)}</span>
          <a class="file-row-name" href="${contentUrl}" target="_blank" rel="noopener" title="Open ${escapeHtml(name)} in a new tab">${escapeHtml(name)}</a>
          <span class="file-row-meta">${escapeHtml(meta)}</span>
          ${previewBtn}
          <a class="btn ghost small file-row-download" href="${filesUrl(chatId, '/download', path)}" download="${escapeHtml(name)}" title="Download ${escapeHtml(name)}">⬇</a>
        </div>`);
      }
    }
    els.filesList.innerHTML = rows.length ? rows.join('') : '<div class="file-empty">This folder is empty.</div>';
    const count = (data.entries || []).length;
    const parts = [`${count} item${count === 1 ? '' : 's'}`];
    if (data.truncated) parts.push('list truncated — use ⬇ All or open a subfolder');
    els.filesFoot.textContent = parts.join(' · ');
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

  // ---------- Chat / team context menu ----------
  function chatMenuChats(target) {
    if (!target) return [];
    if (target.type === 'team') {
      return state.chats.filter((c) => c.team_id === target.id);
    }
    const chat = state.chats.find((c) => c.id === target.id);
    return chat ? [chat] : [];
  }

  function closeChatMenu() {
    els.chatMenu.classList.add('hidden');
    contextMenuChatTarget = null;
    contextMenuChatWorkspaceId = null;
  }

  function workspaceActionItemsHtml(ws, opts = {}) {
    const includeUsage = opts.includeUsage !== false;
    return `
      ${includeUsage ? '<button type="button" class="context-menu-item" data-ws-action="usage">📊 <span>Token usage &amp; plot</span></button>' : ''}
      <button type="button" class="context-menu-item" data-ws-action="download-md">⬇ <span>Download conversations (.md)</span></button>
      <button type="button" class="context-menu-item" data-ws-action="download-json">⬇ <span>Download conversations (.json)</span></button>
      <div class="context-menu-sep"></div>
      <button type="button" class="context-menu-item" data-ws-action="archive">${ws.archived ? '📂' : '📦'} <span>${ws.archived ? 'Unarchive workspace' : 'Archive workspace'}</span></button>
      <div class="context-menu-sep"></div>
      <button type="button" class="context-menu-item danger" data-ws-action="delete">🗑 <span>Delete workspace…</span></button>`;
  }

  function openChatMenu(target, x, y) {
    const chats = chatMenuChats(target);
    if (!chats.length) return;
    contextMenuChatTarget = target;
    const ws = workspaceById(chats[0].workspace_id);
    contextMenuChatWorkspaceId = ws ? ws.id : null;
    const title = target.type === 'team'
      ? (chats[0].team_name || 'Agent team')
      : chats[0].title;
    const canPause = chats.some((c) => c.status === 'working' || c.status === 'starting');
    const canResume = chats.some((c) =>
      c.limit_hit == null &&
      c.restore_state !== 'canceled' &&
      (c.restore_state === 'interrupted' ||
        ((c.has_session || c.status === 'exited') &&
          c.status !== 'working' &&
          c.status !== 'starting')));
    const newTeamItem = target.type === 'team'
      ? '<button type="button" class="context-menu-item" data-chat-action="new-team-from-config">👥 <span>New team from this configuration</span></button>'
      : '';
    const usageScopeText = target.type === 'team' ? 'this team' : 'this agent';
    els.chatMenu.innerHTML = `
      <div class="context-menu-title">${escapeHtml(title)}</div>
      <button type="button" class="context-menu-item" data-chat-action="usage">📊 <span>Token usage &amp; plot (${usageScopeText})</span></button>
      <div class="context-menu-sep"></div>
      <button type="button" class="context-menu-item" data-chat-action="pause" ${canPause ? '' : 'disabled'}>⏸ <span>Pause execution</span></button>
      <button type="button" class="context-menu-item" data-chat-action="resume" ${canResume ? '' : 'disabled'}>▶ <span>Resume execution</span></button>
      <div class="context-menu-sep"></div>
      ${newTeamItem}
      <button type="button" class="context-menu-item" data-chat-action="edit-settings">✎ <span>Edit settings</span></button>
      ${ws ? `<div class="context-menu-sep"></div>${workspaceActionItemsHtml(ws, { includeUsage: false })}` : ''}`;
    els.chatMenu.classList.remove('hidden');
    const rect = els.chatMenu.getBoundingClientRect();
    const left = Math.max(8, Math.min(x, window.innerWidth - rect.width - 8));
    const top = Math.max(8, Math.min(y, window.innerHeight - rect.height - 8));
    els.chatMenu.style.left = `${left}px`;
    els.chatMenu.style.top = `${top}px`;
  }

  async function performChatAction(action) {
    const target = contextMenuChatTarget;
    if (!target) return;
    const chats = chatMenuChats(target);
    const workspaceId = contextMenuChatWorkspaceId || chats[0]?.workspace_id || null;
    closeChatMenu();
    if (action === 'usage') {
      if (workspaceId) {
        openUsageModal(workspaceId, target.type === 'team' ? 'team' : 'agent', target.id);
      }
      return;
    }
    if (action === 'new-team-from-config') {
      await openNewTeamFromConfig(target.id);
      return;
    }
    if (action === 'edit-settings') {
      if (target.type === 'team') {
        await openEditTeamSettings(target.id);
      } else {
        const chat = state.chats.find((c) => c.id === target.id);
        openEditChatSettings(chat);
      }
      return;
    }
    try {
      if (target.type === 'team') {
        await api(`/api/teams/${encodeURIComponent(target.id)}/${action}`, { method: 'POST' });
      } else {
        await api(`/api/chats/${encodeURIComponent(target.id)}/${action}`, { method: 'POST' });
      }
      toast(action === 'pause' ? 'Paused execution' : 'Resumed execution', 'success');
      setTimeout(fetchState, 300);
      if (selectedId && chats.some((c) => c.id === selectedId)) {
        setTimeout(() => refreshSelectedMessages(selectedId), 500);
      }
    } catch (err) {
      toast(err.message, 'error');
    }
  }

  function openWorkspaceMenu(ws, x, y) {
    if (!ws) return;
    contextMenuWorkspaceId = ws.id;
    els.workspaceMenu.innerHTML = `
      <div class="context-menu-title">${escapeHtml(ws.label || ws.id)}</div>${workspaceActionItemsHtml(ws)}`;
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

  async function performWorkspaceAction(action, explicitWsId = null) {
    const wsId = explicitWsId || contextMenuWorkspaceId;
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
          localStorage.setItem('stormo-archived-open', '1');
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
      const ok = confirm(`Delete workspace "${label}" and close its ${chats.length} agent pane${chats.length === 1 ? '' : 's'}?\n\nConversations and agent sessions will be removed from Roost. Download conversations first if you need a copy.`);
      if (!ok) return;
      const selected = selectedChat();
      const selectedInWorkspace = Boolean(selected && selected.workspace_id === wsId);
      try {
        await api(`/api/workspaces/${encodeURIComponent(wsId)}`, { method: 'DELETE' });
        if (selectedInWorkspace) {
          selectedId = null;
          currentMessagesRevision = null;
          selectedMessages = [];
          localStorage.removeItem('stormo-selected');
        }
        toast(`Workspace "${label}" deleted`, 'success');
        await refreshAfterWorkspaceMutation();
      } catch (err) {
        toast(err.message, 'error');
      }
    }
  }

  // ---------- Token usage modal (workspace / team / agent scope) ----------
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

  function usageScopeLabel(scope) {
    if (scope === 'team') return 'Team';
    if (scope === 'agent' || scope === 'chat') return 'Agent';
    return 'Workspace';
  }

  function usageTargetLabel(target) {
    if (!target) return '';
    if (target.scope === 'team') {
      const member = state.chats.find((c) => c.team_id === target.id);
      return member?.team_name || target.id;
    }
    if (target.scope === 'agent') {
      const chat = state.chats.find((c) => c.id === target.id);
      return chat?.title || target.id;
    }
    const ws = workspaceById(target.workspaceId);
    return ws?.label || target.workspaceId;
  }

  function usageEndpoint(target) {
    if (target.scope === 'team') return `/api/teams/${encodeURIComponent(target.id)}/usage`;
    if (target.scope === 'agent') return `/api/chats/${encodeURIComponent(target.id)}/usage`;
    return `/api/workspaces/${encodeURIComponent(target.workspaceId)}/usage`;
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
    const teams = data.teams || [];
    const standalone = data.standalone || null;
    const scope = data.scope || (usageTarget?.scope || 'workspace');
    const bucketMs = data.bucket_ms || 0;
    const scopeText = usageScopeLabel(scope).toLowerCase();
    els.usageTitle.textContent = `${usageScopeLabel(scope)} usage · ${data.scope_label || usageTargetLabel(usageTarget)}`;
    els.usageBackBtn.classList.toggle('hidden', scope === 'workspace');
    els.usageTotals.innerHTML = [
      ['Total tokens', formatNumber(totals.tokens), `all agents in this ${scopeText}`],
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

    const showTeams = scope === 'workspace';
    els.usageTeamsSection.classList.toggle('hidden', !showTeams);
    if (showTeams) {
      const teamRows = teams.map((t) => `<tr class="usage-click-row" data-usage-team="${escapeHtml(t.team_id)}" title="Show token usage for this team">
        <td class="agent-cell">${escapeHtml(t.name || t.team_id)}</td>
        <td class="num">${formatNumber(t.used_agents)} / ${formatNumber(t.agents)}</td>
        <td class="num">${formatNumber(t.requests)}</td>
        <td class="num">${formatNumber(t.input)}</td>
        <td class="num">${formatNumber(t.output)}</td>
        <td class="num">${formatNumber(t.cache_read)}</td>
        <td class="num">${formatNumber(t.cache_write)}</td>
        <td class="num"><strong>${formatNumber(t.tokens)}</strong></td>
      </tr>`);
      if (standalone && Number(standalone.agents || 0) > 0) {
        teamRows.push(`<tr>
          <td class="agent-cell"><span class="muted">No team (standalone agents)</span></td>
          <td class="num">${formatNumber(standalone.used_agents)} / ${formatNumber(standalone.agents)}</td>
          <td class="num">${formatNumber(standalone.requests)}</td>
          <td class="num">${formatNumber(standalone.input)}</td>
          <td class="num">${formatNumber(standalone.output)}</td>
          <td class="num">${formatNumber(standalone.cache_read)}</td>
          <td class="num">${formatNumber(standalone.cache_write)}</td>
          <td class="num"><strong>${formatNumber(standalone.tokens)}</strong></td>
        </tr>`);
      }
      els.usageTeamsBody.innerHTML = teamRows.length
        ? teamRows.join('')
        : '<tr><td colspan="8" class="muted">No teams in this workspace</td></tr>';
    }

    if (scope === 'workspace') {
      els.usageAgentsTitle.textContent = 'Per agent';
      els.usageAgentsHint.textContent = 'Select an agent to scope the usage stats';
      els.usageAgentsHint.classList.remove('hidden');
    } else if (scope === 'team') {
      els.usageAgentsTitle.textContent = 'Team agents';
      els.usageAgentsHint.textContent = 'Select an agent to scope the usage stats';
      els.usageAgentsHint.classList.remove('hidden');
    } else {
      els.usageAgentsTitle.textContent = 'Agent';
      els.usageAgentsHint.textContent = '';
      els.usageAgentsHint.classList.add('hidden');
    }
    if (!agents.length) {
      els.usageAgentsBody.innerHTML = `<tr><td colspan="9" class="muted">${scope === 'agent' ? 'No agent' : 'No agents in this scope'}</td></tr>`;
    } else {
      els.usageAgentsBody.innerHTML = agents.map((a) => {
        const teamCell = a.team_id
          ? `${escapeHtml(a.team_name || a.team_id)}${a.team_role === 'master' ? ' <span class="muted">(master)</span>' : ''}`
          : '<span class="muted">—</span>';
        return `<tr class="usage-click-row" data-usage-agent="${escapeHtml(a.chat_id)}" title="Show token usage for this agent">
        <td class="agent-cell" title="${escapeHtml(a.title || a.agent_name || a.chat_id)}${a.model ? ` · ${escapeHtml(a.model)}` : ''}">${escapeHtml(a.title || a.chat_id)} <span class="muted">${escapeHtml(a.agent_name || '')}</span></td>
        <td class="agent-cell">${teamCell}</td>
        <td>${escapeHtml(a.status || '')}</td>
        <td class="num">${formatNumber(a.requests)}</td>
        <td class="num">${formatNumber(a.input)}</td>
        <td class="num">${formatNumber(a.output)}</td>
        <td class="num">${formatNumber(a.cache_read)}</td>
        <td class="num">${formatNumber(a.cache_write)}</td>
        <td class="num"><strong>${formatNumber(a.tokens)}</strong></td>
      </tr>`;
      }).join('');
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
    const target = usageTarget;
    if (!target) return;
    const seq = ++usageRequestSeq;
    els.usageError.classList.add('hidden');
    const params = new URLSearchParams();
    const range = els.usageRange.value || 'all';
    if (range !== 'all') {
      const span = range === '24h' ? 86_400_000 : range === '7d' ? 7 * 86_400_000 : 30 * 86_400_000;
      params.set('from_ms', String(Date.now() - span));
    }
    const qs = params.toString();
    try {
      const data = await api(`${usageEndpoint(target)}${qs ? `?${qs}` : ''}`);
      if (seq !== usageRequestSeq || usageTarget !== target) return;
      usageData = data;
      renderUsage();
    } catch (err) {
      if (seq !== usageRequestSeq || usageTarget !== target) return;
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

  async function openUsageModal(workspaceId, scope = 'workspace', id = null, keepRange = false) {
    const normalizedScope = scope === 'chat' ? 'agent' : scope;
    const target = {
      workspaceId,
      scope: normalizedScope,
      id: normalizedScope === 'workspace' ? workspaceId : (id || workspaceId),
    };
    usageTarget = target;
    usageData = null;
    usageRequestSeq += 1;
    els.usageTitle.textContent = `${usageScopeLabel(normalizedScope)} usage · ${usageTargetLabel(target)}`;
    els.usageBackBtn.classList.toggle('hidden', normalizedScope === 'workspace');
    if (!keepRange) els.usageRange.value = 'all';
    els.usageError.classList.add('hidden');
    els.usageTotals.innerHTML = '';
    els.usagePlotMeta.textContent = '';
    els.usagePlot.innerHTML = '<div class="usage-empty">Loading usage…</div>';
    els.usageLegend.innerHTML = '';
    els.usageTeamsSection.classList.add('hidden');
    els.usageTeamsBody.innerHTML = '<tr><td colspan="8" class="muted">Loading…</td></tr>';
    els.usageAgentsBody.innerHTML = '<tr><td colspan="9" class="muted">Loading…</td></tr>';
    els.usageSeriesBody.innerHTML = '<tr><td colspan="7" class="muted">Loading…</td></tr>';
    openModal(els.usageModal);
    await loadUsage();
  }

  function exportUsageCsv() {
    if (!usageData || !usageTarget) {
      toast('No usage data to export', 'error');
      return;
    }
    const label = usageData.scope_label || usageTargetLabel(usageTarget);
    const scope = usageData.scope || usageTarget.scope;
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
      `usage-${scope}-${safeDownloadName(label)}-${range}.csv`,
      `${header}\n${lines.join('\n')}${lines.length ? '\n' : ''}`,
      'text/csv',
    );
    toast('Usage CSV exported', 'success');
  }

  function exportUsageJson() {
    if (!usageData || !usageTarget) {
      toast('No usage data to export', 'error');
      return;
    }
    const label = usageData.scope_label || usageTargetLabel(usageTarget);
    const scope = usageData.scope || usageTarget.scope;
    const range = els.usageRange.value || 'all';
    downloadText(
      `usage-${scope}-${safeDownloadName(label)}-${range}.json`,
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
    if (el === els.customGridModal) customGridDraft = null;
  }
  function closeAllModals() {
    [els.usageModal, els.newTeamModal, els.addTeamAgentModal, els.newChatModal, els.networkModal, els.terminalModal, els.filePreviewModal, els.renameModal, els.settingsModal, els.customGridModal].forEach(closeModal);
    if (els.usageModal && !els.usageModal.classList.contains('hidden')) {
      usageTarget = null;
      usageData = null;
      usageRequestSeq += 1;
    }
    closeWorkspaceMenu();
    closeChatMenu();
  }

  const MODEL_OPTION_IDS = {
    thinking_level: 'ThinkingLevel',
    reasoning: 'Reasoning',
    supports_images: 'SupportsImages',
    context_window: 'ContextWindow',
    max_tokens: 'MaxTokens',
    temperature: 'Temperature',
    top_p: 'TopP',
    extra: 'ExtraModelOptions',
  };

  function providerTemplates() {
    return Array.isArray(modelsInfo && modelsInfo.providers) ? modelsInfo.providers : [];
  }

  function findProviderTemplate(id) {
    const key = String(id || '').trim().toLowerCase();
    if (!key) return null;
    return providerTemplates().find((p) => (
      String(p.id || '').toLowerCase() === key
      || String(p.provider || '').toLowerCase() === key
      || String(p.name || '').toLowerCase() === key
    )) || null;
  }

  function findProviderModel(template, modelId) {
    const key = String(modelId || '').trim().toLowerCase();
    if (!template || !key) return null;
    return (template.models || []).find((m) => String(m.id || '').toLowerCase() === key) || null;
  }

  function providerOptionsHtml(selected, allowEmpty = false) {
    const list = providerTemplates();
    const selectedValue = String(selected || '');
    let html = allowEmpty ? '<option value="">Use team default</option>' : '';
    let found = false;
    for (const p of list) {
      const id = p.id || p.provider || '';
      if (!id) continue;
      const name = p.name || id;
      const sub = p.provider && p.provider !== id ? ` (${p.provider})` : '';
      if (id === selectedValue) found = true;
      html += `<option value="${escapeHtml(id)}"${id === selectedValue ? ' selected' : ''}>${escapeHtml(name + sub)}</option>`;
    }
    if (selectedValue && !found) {
      html = `<option value="${escapeHtml(selectedValue)}" selected>${escapeHtml(selectedValue)}</option>` + html;
    }
    return html;
  }

  function fillProviderSelect(select, selected, allowEmpty = false) {
    if (!select) return;
    const list = providerTemplates();
    const fallback = !allowEmpty && list.length ? (list[0].id || list[0].provider || '') : '';
    const value = selected || fallback;
    select.innerHTML = providerOptionsHtml(value, allowEmpty);
    select.value = value;
  }

  function modelOptionControl(scope, prefix, key) {
    const suffix = MODEL_OPTION_IDS[key];
    if (prefix) return document.getElementById(`${prefix}${suffix}`);
    return scope ? scope.querySelector(`[data-opt="${key}"]`) : null;
  }

  function extraJsonFromOptions(opts) {
    const o = opts && typeof opts === 'object' ? opts : {};
    const extra = {};
    if (o.extra && typeof o.extra === 'object' && !Array.isArray(o.extra)) Object.assign(extra, o.extra);
    if (o.compat && typeof o.compat === 'object' && !extra.compat) extra.compat = o.compat;
    if (o.sampling_params && typeof o.sampling_params === 'object' && !extra.samplingParams) extra.samplingParams = o.sampling_params;
    return Object.keys(extra).length ? JSON.stringify(extra, null, 2) : '';
  }

  function fillModelOptions(scope, prefix, opts) {
    const o = opts && typeof opts === 'object' ? opts : {};
    const setVal = (key, value) => {
      const control = modelOptionControl(scope, prefix, key);
      if (control) control.value = value === undefined || value === null ? '' : String(value);
    };
    setVal('thinking_level', o.thinking_level || '');
    setVal('reasoning', o.reasoning === true ? 'true' : (o.reasoning === false ? 'false' : ''));
    setVal('supports_images', o.supports_images === true ? 'true' : (o.supports_images === false ? 'false' : ''));
    setVal('context_window', o.context_window ?? '');
    setVal('max_tokens', o.max_tokens ?? '');
    setVal('temperature', o.temperature ?? '');
    setVal('top_p', o.top_p ?? '');
    setVal('extra', extraJsonFromOptions(o));
  }

  function collectModelOptions(scope, prefix) {
    const out = {};
    const read = (key) => modelOptionControl(scope, prefix, key);
    const thinking = read('thinking_level');
    if (thinking && thinking.value) out.thinking_level = thinking.value;
    const reasoning = read('reasoning');
    if (reasoning && reasoning.value) out.reasoning = reasoning.value === 'true';
    const images = read('supports_images');
    if (images && images.value) out.supports_images = images.value === 'true';
    const readNumber = (key, integer = false) => {
      const control = read(key);
      if (!control) return undefined;
      const raw = control.value.trim();
      if (!raw) return undefined;
      const value = Number(raw);
      if (!Number.isFinite(value)) throw new Error('Model options must contain valid numbers');
      return integer ? Math.trunc(value) : value;
    };
    const contextWindow = readNumber('context_window', true);
    if (contextWindow !== undefined) out.context_window = contextWindow;
    const maxTokens = readNumber('max_tokens', true);
    if (maxTokens !== undefined) out.max_tokens = maxTokens;
    const temperature = readNumber('temperature');
    if (temperature !== undefined) out.temperature = temperature;
    const topP = readNumber('top_p');
    if (topP !== undefined) out.top_p = topP;
    const extraControl = read('extra');
    const extraRaw = extraControl ? extraControl.value.trim() : '';
    if (extraRaw) {
      let parsed;
      try {
        parsed = JSON.parse(extraRaw);
      } catch {
        throw new Error('Advanced model JSON is invalid');
      }
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        throw new Error('Advanced model JSON must be an object');
      }
      out.extra = parsed;
    }
    return Object.keys(out).length ? out : null;
  }

  function applyModelDefaultsForSelection(scope, prefix, providerId, modelId) {
    const template = findProviderTemplate(providerId);
    const model = findProviderModel(template, modelId);
    fillModelOptions(scope, prefix, model && model.options ? model.options : {});
  }

  function modelPickerStateFor(root) {
    let st = modelPickerStates.get(root);
    if (!st) {
      st = { query: '', collapsed: new Set() };
      modelPickerStates.set(root, st);
    }
    if (!(st.collapsed instanceof Set)) st.collapsed = new Set();
    return st;
  }

  function safeCollectedModelOptions(scope, prefix) {
    try {
      return collectModelOptions(scope, prefix);
    } catch (err) {
      return null;
    }
  }

  function normalizedOptionsForMatch(opts) {
    const o = { ...(opts && typeof opts === 'object' ? opts : {}) };
    if (o.extra && typeof o.extra === 'object' && !Array.isArray(o.extra)) {
      const extra = { ...o.extra };
      if (!o.compat && extra.compat && typeof extra.compat === 'object' && !Array.isArray(extra.compat)) {
        o.compat = extra.compat;
        delete extra.compat;
      }
      if (!o.sampling_params && extra.samplingParams && typeof extra.samplingParams === 'object' && !Array.isArray(extra.samplingParams)) {
        o.sampling_params = extra.samplingParams;
        delete extra.samplingParams;
      }
      if (Object.keys(extra).length) o.extra = extra;
      else delete o.extra;
    }
    return o;
  }

  function stableOptionsString(opts) {
    if (!opts || typeof opts !== 'object') return '';
    const normalized = normalizedOptionsForMatch(opts);
    const out = {};
    for (const key of Object.keys(normalized).sort()) {
      const value = normalized[key];
      if (value && typeof value === 'object' && !Array.isArray(value)) {
        const nested = {};
        for (const nk of Object.keys(value).sort()) nested[nk] = value[nk];
        out[key] = nested;
      } else {
        out[key] = value;
      }
    }
    return JSON.stringify(out);
  }

  function modelOptionsSummary(opts) {
    if (!opts || typeof opts !== 'object') return '';
    const parts = [];
    if (opts.thinking_level) parts.push(`thinking ${opts.thinking_level}`);
    if (opts.temperature !== undefined && opts.temperature !== null) parts.push(`temp ${opts.temperature}`);
    if (opts.top_p !== undefined && opts.top_p !== null) parts.push(`top_p ${opts.top_p}`);
    if (opts.context_window) parts.push(`${Math.round(opts.context_window / 1000)}k ctx`);
    if (opts.supports_images === true) parts.push('images');
    if (opts.reasoning === true) parts.push('reasoning');
    return parts.join(' · ');
  }

  function modelPickerDisplayText(root) {
    const { providerEl, modelEl, options } = root._modelPicker;
    const pid = providerEl.value.trim();
    const mid = modelEl.value.trim();
    if (!pid && !mid) return options.emptyLabel || 'Select model…';
    const tpl = findProviderTemplate(pid);
    const pname = (tpl && (tpl.name || tpl.id)) || pid || 'Provider';
    if (!mid) return `${pname} / provider default`;
    const entries = tpl && Array.isArray(tpl.models)
      ? tpl.models.filter((m) => String(m.id || '').trim().toLowerCase() === mid.toLowerCase())
      : [];
    let entry = entries[0] || null;
    if (entries.length > 1) {
      const current = safeCollectedModelOptions(options.scope, options.prefix);
      if (current) {
        const expected = stableOptionsString(current);
        entry = entries.find((m) => stableOptionsString(m.options || {}) === expected) || entry;
      }
    }
    const mname = (entry && entry.name) || mid;
    if (entry && entry.name && String(entry.id) !== String(entry.name)) {
      return `${pname} / ${mname} (${entry.id})`;
    }
    return `${pname} / ${mname}`;
  }

  function syncModelPickerRoot(root) {
    if (!root) return;
    const trigger = root.querySelector('[data-model-picker-trigger]');
    const valueEl = root.querySelector('[data-model-picker-value]');
    const text = modelPickerDisplayText(root);
    if (valueEl) valueEl.textContent = text;
    if (trigger) trigger.title = text;
  }

  function syncModelPickerFor(providerEl) {
    if (!providerEl) return;
    const root = providerEl._modelPickerRoot;
    if (root) syncModelPickerRoot(root);
  }

  function syncAllModelPickers() {
    for (const providerEl of [els.ncProvider, els.ntProvider, els.daProvider, els.settingsProvider]) {
      syncModelPickerFor(providerEl);
    }
    document.querySelectorAll('[data-field="provider"]').forEach((providerEl) => syncModelPickerFor(providerEl));
  }

  function modelPickerTreeHtml(root) {
    const st = modelPickerStateFor(root);
    const { providerEl, modelEl, options } = root._modelPicker;
    const query = st.query.trim();
    const currentPid = providerEl.value.trim().toLowerCase();
    const currentMid = modelEl.value.trim().toLowerCase();
    const currentOpts = safeCollectedModelOptions(options.scope, options.prefix);
    const currentOptsStr = currentOpts ? stableOptionsString(currentOpts) : '';
    const providers = providerTemplates()
      .map((p) => {
        const pid = String(p.id || p.provider || '').trim();
        const models = Array.isArray(p.models) ? p.models : [];
        return {
          p,
          pid,
          name: p.name || pid,
          provider: p.provider || '',
          models: models.map((m, index) => ({ model: m, index, id: String(m.id || '').trim() })).filter((m) => m.id),
        };
      })
      .filter((g) => g.pid);
    const groups = [];
    for (const group of providers) {
      const providerHaystack = `${group.name} ${group.pid} ${group.provider}`;
      const providerScore = query ? fuzzyScore(query, providerHaystack) : 1;
      const scoredModels = group.models.map((item) => {
        const haystack = `${item.model.name || ''} ${item.id} ${group.name} ${group.pid}`;
        let score = query ? fuzzyScore(query, haystack) : 1;
        if (query && providerScore >= 0) score = Math.max(score, providerScore);
        return { ...item, score };
      }).filter((item) => !query || item.score >= 0);
      if (query && !scoredModels.length) continue;
      let best = providerScore;
      for (const item of scoredModels) best = Math.max(best, item.score);
      groups.push({ ...group, models: scoredModels, best });
    }
    if (query) {
      groups.sort((a, b) => b.best - a.best || a.name.localeCompare(b.name));
      for (const group of groups) {
        group.models.sort((a, b) => b.score - a.score || (a.model.name || a.id).localeCompare(b.model.name || b.id));
      }
    }
    const clearHtml = options.allowEmpty
      ? `<button type="button" class="model-picker-item model-picker-clear${!currentPid && !currentMid ? ' active' : ''}" data-picker-empty>
          <span class="model-picker-item-name">↳ ${escapeHtml(options.emptyLabel || 'Use default')}</span>
        </button>`
      : '';
    if (!groups.length) {
      let customHtml = '';
      if (query) {
        const fallbackPid = providerEl.value.trim()
          || (providerTemplates()[0] ? (providerTemplates()[0].id || providerTemplates()[0].provider) : '');
        if (fallbackPid) {
          customHtml = `<button type="button" class="model-picker-item model-picker-custom" data-picker-custom="${escapeHtml(query)}">
            <span class="model-picker-item-name">Use custom model id “${escapeHtml(query)}”</span>
            <span class="model-picker-item-meta muted">Provider: ${escapeHtml(fallbackPid)}</span>
          </button>`;
        }
      }
      return `${clearHtml}<div class="model-picker-empty">${query ? `No provider or model matches “${escapeHtml(query)}”.` : 'No provider/model templates yet. Add one in Settings → Provider / model templates.'}</div>${customHtml}`;
    }
    const groupsHtml = groups.map((group) => {
      const collapsed = !query && st.collapsed.has(group.pid);
      const itemHtml = group.models.map((item) => {
        const m = item.model;
        const matchesProvider = currentPid && (currentPid === group.pid.toLowerCase()
          || currentPid === String(group.provider || '').toLowerCase());
        const matchesModel = currentMid && item.id.toLowerCase() === currentMid;
        let active = Boolean(matchesProvider && matchesModel);
        if (active && group.models.filter((x) => x.id.toLowerCase() === currentMid).length > 1) {
          active = stableOptionsString(m.options || {}) === (currentOptsStr || '');
        }
        const summary = modelOptionsSummary(m.options);
        const label = m.name || item.id;
        const meta = summary ? `${item.id} · ${summary}` : item.id;
        return `<button type="button" class="model-picker-item${active ? ' active' : ''}" data-picker-item="${escapeHtml(group.pid)}" data-picker-index="${item.index}">
          <span class="model-picker-item-name">${escapeHtml(label)}</span>
          <span class="model-picker-item-meta muted">${escapeHtml(meta)}</span>
        </button>`;
      }).join('');
      const sub = group.provider && group.provider !== group.pid ? ` · ${group.provider}` : '';
      return `<div class="model-picker-group${collapsed ? ' collapsed' : ''}">
        <button type="button" class="model-picker-group-head" data-picker-toggle="${escapeHtml(group.pid)}">
          <span class="chev">▾</span>
          <span class="model-picker-group-icon">📦</span>
          <span class="model-picker-group-label">${escapeHtml(group.name)}<span class="muted">${escapeHtml(sub)}</span></span>
          <span class="muted model-picker-group-count">${group.models.length}</span>
        </button>
        <div class="model-picker-group-body">${itemHtml}</div>
      </div>`;
    }).join('');
    let customHtml = '';
    if (query) {
      const fallbackPid = providerEl.value.trim()
        || (providerTemplates()[0] ? (providerTemplates()[0].id || providerTemplates()[0].provider) : '');
      if (fallbackPid) {
        customHtml = `<button type="button" class="model-picker-item model-picker-custom" data-picker-custom="${escapeHtml(query)}">
          <span class="model-picker-item-name">Use custom model id “${escapeHtml(query)}”</span>
          <span class="model-picker-item-meta muted">Provider: ${escapeHtml(fallbackPid)}</span>
        </button>`;
      }
    }
    return `${clearHtml}<div class="model-picker-tree">${groupsHtml}</div>${customHtml}`;
  }

  function renderModelPickerTree(root) {
    const tree = root.querySelector('[data-model-picker-tree]');
    if (!tree) return;
    tree.innerHTML = modelPickerTreeHtml(root);
    const search = root.querySelector('[data-model-picker-search]');
    const clearBtn = root.querySelector('[data-model-picker-search-clear]');
    if (clearBtn) clearBtn.classList.toggle('hidden', !(search && search.value.trim()));
  }

  function positionModelPickerMenu(root) {
    const menu = root.querySelector('[data-model-picker-menu]');
    const trigger = root.querySelector('[data-model-picker-trigger]');
    if (!menu || !trigger || menu.classList.contains('hidden')) return;
    const rect = trigger.getBoundingClientRect();
    const width = Math.max(340, Math.min(540, rect.width));
    const left = Math.min(Math.max(8, rect.left), Math.max(8, window.innerWidth - width - 8));
    const spaceBelow = window.innerHeight - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const openUp = spaceBelow < 220 && spaceAbove > spaceBelow;
    const maxHeight = Math.max(180, Math.min(380, openUp ? spaceAbove : spaceBelow));
    menu.style.left = `${left}px`;
    menu.style.width = `${width}px`;
    menu.style.maxHeight = `${maxHeight}px`;
    if (openUp) {
      menu.style.top = '';
      menu.style.bottom = `${window.innerHeight - rect.top + 4}px`;
    } else {
      menu.style.bottom = '';
      menu.style.top = `${rect.bottom + 4}px`;
    }
  }

  function closeAllModelPickers(exceptRoot = null) {
    document.querySelectorAll('[data-model-picker]').forEach((root) => {
      if (root === exceptRoot) return;
      const menu = root.querySelector('[data-model-picker-menu]');
      if (menu) menu.classList.add('hidden');
    });
    if (openModelPickerRoot && openModelPickerRoot !== exceptRoot) openModelPickerRoot = null;
  }

  function openModelPicker(root) {
    syncModelPickerRoot(root);
    closeAllModelPickers(root);
    const st = modelPickerStateFor(root);
    st.query = '';
    const menu = root.querySelector('[data-model-picker-menu]');
    const search = root.querySelector('[data-model-picker-search]');
    if (search) search.value = '';
    renderModelPickerTree(root);
    if (menu) menu.classList.remove('hidden');
    openModelPickerRoot = root;
    positionModelPickerMenu(root);
    if (search) {
      requestAnimationFrame(() => {
        search.focus();
        search.select();
      });
    }
  }

  function closeModelPicker(root) {
    const menu = root && root.querySelector('[data-model-picker-menu]');
    if (menu) menu.classList.add('hidden');
    if (openModelPickerRoot === root) openModelPickerRoot = null;
  }

  function setModelPickerSelection(root, providerId, modelId, modelOptions, clearOptions = false) {
    if (!root) return;
    const { providerEl, modelEl, options } = root._modelPicker;
    const pid = String(providerId || '').trim();
    const mid = String(modelId || '').trim();
    if (pid) {
      fillProviderSelect(providerEl, pid, options.allowEmpty === true);
      providerEl.value = pid;
    } else {
      providerEl.value = '';
    }
    modelEl.value = mid;
    if (clearOptions) fillModelOptions(options.scope, options.prefix, {});
    else if (modelOptions && typeof modelOptions === 'object') fillModelOptions(options.scope, options.prefix, modelOptions);
    closeModelPicker(root);
    syncModelPickerRoot(root);
  }

  function attachModelPicker(providerEl, modelEl, options = {}) {
    if (!providerEl || !modelEl) return null;
    if (providerEl._modelPickerRoot) {
      syncModelPickerRoot(providerEl._modelPickerRoot);
      return providerEl._modelPickerRoot;
    }
    const legacyRow = providerEl.closest('.field-row');
    if (!legacyRow || !legacyRow.parentNode) return null;
    const wrapper = document.createElement('div');
    wrapper.className = 'field model-picker-field';
    const label = options.label || 'Provider / model';
    wrapper.innerHTML = `<span>${escapeHtml(label)}</span>
      <div class="model-picker" data-model-picker>
        <button type="button" class="model-picker-trigger" data-model-picker-trigger aria-haspopup="listbox">
          <span class="model-picker-value" data-model-picker-value>Select model…</span>
          <span class="chev">▾</span>
        </button>
        <div class="model-picker-menu hidden" data-model-picker-menu role="listbox">
          <div class="model-picker-search-wrap">
            <span class="model-picker-search-icon">⌕</span>
            <input type="search" class="model-picker-search" data-model-picker-search placeholder="Fuzzy search providers or models…" autocomplete="off">
            <button type="button" class="model-picker-search-clear hidden" data-model-picker-search-clear title="Clear search">×</button>
          </div>
          <div class="model-picker-tree-wrap" data-model-picker-tree></div>
        </div>
      </div>`;
    legacyRow.parentNode.insertBefore(wrapper, legacyRow);
    legacyRow.classList.add('model-legacy-row');
    const root = wrapper.querySelector('[data-model-picker]');
    root._modelPicker = {
      providerEl,
      modelEl,
      options: {
        scope: options.scope || document,
        prefix: options.prefix ?? null,
        allowEmpty: options.allowEmpty === true,
        emptyLabel: options.emptyLabel || 'Use default',
      },
    };
    providerEl._modelPickerRoot = root;
    modelEl._modelPickerRoot = root;
    const trigger = root.querySelector('[data-model-picker-trigger]');
    const menu = root.querySelector('[data-model-picker-menu]');
    const search = root.querySelector('[data-model-picker-search]');
    const clearSearch = root.querySelector('[data-model-picker-search-clear]');
    trigger.addEventListener('click', (event) => {
      event.preventDefault();
      event.stopPropagation();
      if (menu.classList.contains('hidden')) openModelPicker(root);
      else closeModelPicker(root);
    });
    search.addEventListener('input', () => {
      const st = modelPickerStateFor(root);
      st.query = search.value || '';
      renderModelPickerTree(root);
      positionModelPickerMenu(root);
    });
    search.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        closeModelPicker(root);
        trigger.focus();
      } else if (event.key === 'Enter') {
        event.preventDefault();
        const first = root.querySelector('[data-picker-item]:not(.active), [data-picker-item].active') || root.querySelector('[data-picker-item], [data-picker-custom]');
        if (first) first.click();
      }
    });
    if (clearSearch) {
      clearSearch.addEventListener('click', () => {
        search.value = '';
        const st = modelPickerStateFor(root);
        st.query = '';
        renderModelPickerTree(root);
        positionModelPickerMenu(root);
        search.focus();
      });
    }
    root.addEventListener('click', (event) => {
      event.stopPropagation();
      const toggle = event.target.closest('[data-picker-toggle]');
      if (toggle) {
        const pid = toggle.getAttribute('data-picker-toggle') || '';
        const st = modelPickerStateFor(root);
        if (st.collapsed.has(pid)) st.collapsed.delete(pid);
        else st.collapsed.add(pid);
        renderModelPickerTree(root);
        positionModelPickerMenu(root);
        return;
      }
      const item = event.target.closest('[data-picker-item]');
      if (item) {
        const pid = item.getAttribute('data-picker-item') || '';
        const idx = Number.parseInt(item.getAttribute('data-picker-index') || '', 10);
        const tpl = findProviderTemplate(pid);
        const entry = tpl && Array.isArray(tpl.models) && Number.isFinite(idx) ? tpl.models[idx] : null;
        if (entry) setModelPickerSelection(root, pid, entry.id || '', entry.options || {});
        return;
      }
      const emptyBtn = event.target.closest('[data-picker-empty]');
      if (emptyBtn) {
        const { providerEl, modelEl, options } = root._modelPicker;
        providerEl.value = '';
        modelEl.value = '';
        fillModelOptions(options.scope, options.prefix, {});
        closeModelPicker(root);
        syncModelPickerRoot(root);
        return;
      }
      const customBtn = event.target.closest('[data-picker-custom]');
      if (customBtn) {
        const customId = customBtn.getAttribute('data-picker-custom') || '';
        const { providerEl, options } = root._modelPicker;
        const pid = providerEl.value.trim()
          || (providerTemplates()[0] ? (providerTemplates()[0].id || providerTemplates()[0].provider) : '');
        if (!pid || !customId) return;
        const tpl = findProviderTemplate(pid);
        const entry = findProviderModel(tpl, customId);
        setModelPickerSelection(root, pid, customId, entry && entry.options ? entry.options : {}, !entry);
      }
    });
    syncModelPickerRoot(root);
    return root;
  }

  function initModelPickers() {
    attachModelPicker(els.ncProvider, els.ncModel, {
      scope: document,
      prefix: 'nc',
      label: 'Provider / model',
    });
    attachModelPicker(els.ntProvider, els.ntModel, {
      scope: document,
      prefix: 'nt',
      label: 'Provider / model (team default)',
    });
    attachModelPicker(els.daProvider, els.daModel, {
      scope: document,
      prefix: 'da',
      label: 'Provider / model',
    });
    attachModelPicker(els.settingsProvider, els.settingsModel, {
      scope: document,
      prefix: 'settings',
      label: 'Default provider / model',
      allowEmpty: true,
      emptyLabel: 'Use environment default',
    });
    document.addEventListener('click', (event) => {
      if (!event.target.closest('[data-model-picker]')) closeAllModelPickers();
    });
    window.addEventListener('resize', () => {
      if (openModelPickerRoot) positionModelPickerMenu(openModelPickerRoot);
    });
    window.addEventListener('scroll', () => {
      if (openModelPickerRoot) positionModelPickerMenu(openModelPickerRoot);
    }, true);
  }

  function populateModelInputs() {
    const providerList = $('providerList');
    const modelList = $('modelList');
    const providers = providerTemplates();
    if (providerList) {
      providerList.innerHTML = providers
        .map((p) => `<option value="${escapeHtml(p.id || p.provider)}"></option>`)
        .join('');
    }
    const models = [];
    for (const p of providers) {
      for (const m of p.models || []) {
        models.push(`${m.id}`);
      }
    }
    const datalistHtml = [...new Set(models)]
      .map((m) => `<option value="${escapeHtml(m)}"></option>`)
      .join('');
    if (modelList) modelList.innerHTML = datalistHtml;
    for (const id of ['ntModelList', 'settingsModelList']) {
      const list = $(id);
      if (list) list.innerHTML = datalistHtml;
    }
    for (const [select, keep] of [
      [els.ncProvider, els.ncProvider?.value || ''],
      [els.ntProvider, els.ntProvider?.value || ''],
      [els.daProvider, els.daProvider?.value || ''],
      [els.settingsProvider, els.settingsProvider?.value || ''],
    ]) {
      if (select) fillProviderSelect(select, keep || settingsDefaults().provider || '');
    }
    document.querySelectorAll('[data-field="provider"]').forEach((select) => {
      const current = select.value || '';
      select.innerHTML = providerOptionsHtml(current, true);
      select.value = current;
    });
    if (els.settingsModal && !els.settingsModal.classList.contains('hidden')) renderSettingsProvidersList();
    syncAllModelPickers();
  }

  function workspaceOptions() {
    const options = ['<option value="__new__">＋ New workspace…</option>'];
    for (const ws of state.workspaces || []) {
      const cwd = ws.cwd ? ` · ${ws.cwd}` : '';
      options.push(`<option value="${escapeHtml(ws.id)}">${escapeHtml(ws.label)}${escapeHtml(cwd)}</option>`);
    }
    return options.join('');
  }

  function pathInsideRoot(root, value) {
    if (!root || !value) return false;
    const cleanRoot = String(root).replace(/\/+$/, '') || '/';
    const cleanValue = String(value).replace(/\/+$/, '') || '/';
    if (cleanRoot === '/') return cleanValue.startsWith('/');
    return cleanValue === cleanRoot || cleanValue.startsWith(`${cleanRoot}/`);
  }

  function slugifyWorkspaceName(value) {
    const slug = String(value || '')
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 40)
      .replace(/-+$/g, '');
    return slug || 'workspace';
  }

  function randomWorkspaceSuffix(length = 8) {
    const alphabet = 'abcdefghijklmnopqrstuvwxyz0123456789';
    const bytes = new Uint8Array(length);
    if (window.crypto && window.crypto.getRandomValues) {
      window.crypto.getRandomValues(bytes);
    } else {
      for (let i = 0; i < bytes.length; i += 1) {
        bytes[i] = Math.floor(Math.random() * 256);
      }
    }
    let out = '';
    for (const byte of bytes) out += alphabet[byte % alphabet.length];
    return out;
  }

  function generatedWorkspacePath(name) {
    const base = '/workspace';
    const slug = slugifyWorkspaceName(name);
    const existing = new Set(
      (state.workspaces || [])
        .map((w) => String(w.cwd || '').replace(/\/+$/, ''))
        .filter(Boolean),
    );
    for (let attempt = 0; attempt < 10; attempt += 1) {
      const candidate = `${base}/${slug}-${randomWorkspaceSuffix()}`;
      if (!existing.has(candidate)) return candidate;
    }
    return `${base}/${slug}-${Date.now().toString(36)}`;
  }

  function generateWorkspacePathForForm(prefix) {
    const isChat = prefix === 'nc';
    const workspaceSelect = isChat ? els.ncWorkspace : els.ntWorkspace;
    const labelWrap = isChat ? els.ncWorkspaceLabelWrap : els.ntWorkspaceLabelWrap;
    const labelInput = isChat ? els.ncWorkspaceLabel : els.ntWorkspaceLabel;
    const cwdInput = isChat ? els.ncCwd : els.ntCwd;
    const nameInput = isChat ? els.ncTitle : els.ntName;
    if (!cwdInput || (workspaceSelect && workspaceSelect.disabled)) return;
    const name = String(nameInput?.value || '').trim();
    if (workspaceSelect) workspaceSelect.value = '__new__';
    if (labelWrap) labelWrap.classList.remove('hidden');
    if (isChat) updateNewChatWorkspaceFields();
    else updateNewTeamWorkspaceFields();
    if (labelInput && !labelInput.value.trim() && name) labelInput.value = name;
    cwdInput.value = generatedWorkspacePath(name || labelInput?.value || '');
    cwdInput.focus();
    cwdInput.select();
  }

  function applyTemplateCwd(workspaceSelect, cwdInput, templateCwd) {
    if (typeof templateCwd !== 'string') return;
    const wsId = workspaceSelect ? workspaceSelect.value : '__new__';
    const ws = wsId && wsId !== '__new__' ? workspaceById(wsId) : null;
    const root = ws ? ws.cwd : '';
    if (!root || pathInsideRoot(root, templateCwd)) cwdInput.value = templateCwd;
  }

  function defaultWorkspaceForCwd(defaultCwd) {
    const target = String(defaultCwd || '/workspace').replace(/\/+$/, '') || '/';
    const workspaces = state.workspaces || [];
    if (target !== '/workspace') {
      const exact = workspaces.find((w) => (String(w.cwd || '').replace(/\/+$/, '') || '/') === target);
      if (exact) return exact;
      const containing = workspaces.find((w) => {
        const root = String(w.cwd || '').replace(/\/+$/, '') || '/';
        return root !== '/workspace' && pathInsideRoot(root, target);
      });
      if (containing) return containing;
      return null;
    }
    return workspaces.find((w) => w.chat_count > 0) || workspaces[0] || null;
  }

  function maybePromoteCwdToNewWorkspace(prefix) {
    const isChat = prefix === 'nc';
    if (isChat ? Boolean(chatModalEditingId) : teamModalMode === 'edit') return;
    const select = isChat ? els.ncWorkspace : els.ntWorkspace;
    const cwdInput = isChat ? els.ncCwd : els.ntCwd;
    const labelWrap = isChat ? els.ncWorkspaceLabelWrap : els.ntWorkspaceLabelWrap;
    const labelInput = isChat ? els.ncWorkspaceLabel : els.ntWorkspaceLabel;
    const nameInput = isChat ? els.ncTitle : els.ntName;
    if (!select || !cwdInput || select.value === '__new__') return;
    const ws = workspaceById(select.value);
    const typed = cwdInput.value.trim();
    if (!ws || !ws.cwd || !typed) return;
    const root = String(ws.cwd).replace(/\/+$/, '') || '/';
    const cleanTyped = typed.replace(/\/+$/, '') || '/';
    const isSharedRoot = root === '/workspace';
    if (isSharedRoot ? cleanTyped !== '/workspace' : !pathInsideRoot(root, typed)) {
      select.value = '__new__';
      if (labelWrap) labelWrap.classList.remove('hidden');
      if (labelInput && !labelInput.value.trim()) labelInput.value = String(nameInput?.value || '').trim();
    }
  }

  function prepareChatModalBase() {
    els.newChatError.classList.add('hidden');
    els.newChatForm.reset();
    els.ncWorkspace.disabled = false;
    const wsRow = els.ncWorkspace.closest('.field-row');
    if (wsRow) wsRow.classList.remove('hidden');
    els.ncWorkspace.innerHTML = workspaceOptions();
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
        const st = pickerStateFor(els.ncSkills);
        const selected = [...st.selected];
        if (selected.length) renderSkillsPicker(els.ncSkills, { selectedIds: selected });
        else renderSkillsPicker(els.ncSkills, { preserveSelection: true });
      }
    });
  }

  function updateChatModalChrome() {
    const editing = Boolean(chatModalEditingId);
    if (els.newChatTitle) els.newChatTitle.textContent = editing ? 'Edit chat settings' : 'New agent chat';
    els.ncSubmit.textContent = editing ? 'Save settings' : 'Create agent';
    if (els.ncCwdGenerate) els.ncCwdGenerate.classList.toggle('hidden', editing);
  }

  function openNewChatModal() {
    chatModalEditingId = null;
    prepareChatModalBase();
    const defaults = settingsDefaults();
    const defaultCwd = String(defaults.cwd || '/workspace').replace(/\/+$/, '') || '/';
    const firstExisting = defaultWorkspaceForCwd(defaults.cwd);
    els.ncWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ncCwd.value = defaultCwd === '/workspace' && firstExisting?.cwd
      ? firstExisting.cwd
      : (defaults.cwd || '/workspace');
    fillProviderSelect(els.ncProvider, defaults.provider || '');
    els.ncModel.value = defaults.model || '';
    const defaultTpl = findProviderTemplate(els.ncProvider.value);
    const defaultTplModel = findProviderModel(defaultTpl, els.ncModel.value);
    fillModelOptions(document, 'nc', (defaults.model_options && Object.keys(defaults.model_options).length)
      ? defaults.model_options
      : (defaultTplModel && defaultTplModel.options ? defaultTplModel.options : {}));
    syncModelPickerFor(els.ncProvider);
    els.ncNetworkPolicy.value = defaults.network_policy || 'allowlist';
    els.ncAllow.value = (defaults.network_allow || []).join('\n');
    updateNewChatNetworkFields();
    els.ncWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ncWorkspaceLabel.value = '';
    applyLimitsToForm('nc', null);
    updateChatModalChrome();
    openModal(els.newChatModal);
    setTimeout(() => els.ncTitle.focus(), 30);
  }

  function openEditChatSettings(chat) {
    if (!chat) return;
    chatModalEditingId = chat.id;
    prepareChatModalBase();
    const defaults = settingsDefaults();
    els.ncWorkspace.value = chat.workspace_id || '__new__';
    els.ncWorkspace.disabled = true;
    const wsRow = els.ncWorkspace.closest('.field-row');
    if (wsRow) wsRow.classList.add('hidden');
    els.ncWorkspaceLabelWrap.classList.add('hidden');
    els.ncWorkspaceLabel.value = '';
    els.ncTitle.value = chat.title || '';
    els.ncCwd.value = chat.cwd || defaults.cwd || '/workspace';
    fillProviderSelect(els.ncProvider, chat.provider || defaults.provider || '');
    let model = chat.model || '';
    if (chat.provider && model.startsWith(`${chat.provider}/`)) model = model.slice(chat.provider.length + 1);
    els.ncModel.value = model || defaults.model || '';
    const editTpl = findProviderTemplate(els.ncProvider.value);
    const editTplModel = findProviderModel(editTpl, els.ncModel.value);
    const savedOpts = chat.model_options && Object.keys(chat.model_options).length
      ? chat.model_options
      : (editTplModel && editTplModel.options ? editTplModel.options : {});
    fillModelOptions(document, 'nc', savedOpts);
    syncModelPickerFor(els.ncProvider);
    const net = chat.network || { mode: defaults.network_policy, allow: defaults.network_allow };
    els.ncNetworkPolicy.value = net.mode || 'allowlist';
    els.ncAllow.value = (net.allow || []).join('\n');
    updateNewChatNetworkFields();
    applyLimitsToForm('nc', chat.limits || null);
    els.ncAgentName.value = chat.agent_name || '';
    els.ncSystemPrompt.value = chat.system_prompt || '';
    const initialSkills = Array.isArray(chat.skills) ? chat.skills.slice() : [];
    const initialSkillTools = resolvedSkillToolIds(chat);
    renderSkillsPicker(els.ncSkills, { selectedIds: initialSkills, toolIds: initialSkillTools });
    fetchSkills().then(() => {
      if (!els.newChatModal.classList.contains('hidden') && chatModalEditingId === chat.id) {
        renderSkillsPicker(els.ncSkills, { selectedIds: initialSkills, toolIds: initialSkillTools });
      }
    });
    updateChatModalChrome();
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
    let modelOptions;
    try {
      modelOptions = collectModelOptions(document, 'nc');
    } catch (err) {
      els.newChatError.textContent = err.message;
      els.newChatError.classList.remove('hidden');
      return;
    }
    const payloadSkills = selectedSkillIds(els.ncSkills);
    const payloadSkillTools = selectedSkillToolIds(els.ncSkills).filter((id) => payloadSkills.includes(id));
    const payload = {
      title,
      workspace_id: workspaceId === '__new__' ? null : workspaceId,
      workspace_label: els.ncWorkspaceLabel.value.trim() || null,
      cwd: els.ncCwd.value.trim(),
      provider: els.ncProvider.value.trim(),
      model: els.ncModel.value.trim(),
      model_options: modelOptions || {},
      agent_name: els.ncAgentName.value.trim(),
      system_prompt: els.ncSystemPrompt.value.trim(),
      skills: payloadSkills,
      skill_tools: payloadSkillTools,
      allow_skill_tools: payloadSkillTools.length > 0,
      limits: collectLimits('nc'),
      network: {
        mode: els.ncNetworkPolicy.value,
        allow,
      },
    };
    const editingId = chatModalEditingId;
    els.ncSubmit.disabled = true;
    els.ncSubmit.textContent = editingId ? 'Saving…' : 'Creating…';
    try {
      if (editingId) {
        await api(`/api/chats/${encodeURIComponent(editingId)}`, { method: 'PATCH', body: payload });
        chatModalEditingId = null;
        closeModal(els.newChatModal);
        toast(`Saved settings for "${title}"`, 'success');
        await new Promise((resolve) => setTimeout(resolve, 350));
        await fetchState();
        renderSidebar();
        renderMain();
        if (selectedId) setTimeout(() => refreshSelectedMessages(selectedId), 250);
      } else {
        const result = await api('/api/chats', { method: 'POST', body: payload });
        closeModal(els.newChatModal);
        toast(`Created "${title}" — Pi is starting`, 'success');
        selectedId = result.chat_id;
        localStorage.setItem('stormo-selected', selectedId);
        currentMessagesRevision = null;
        selectedMessages = [];
        await fetchState();
        selectChat(result.chat_id, { focusInput: true });
      }
    } catch (err) {
      els.newChatError.textContent = err.message || (editingId ? 'Failed to save chat settings' : 'Failed to create chat');
      els.newChatError.classList.remove('hidden');
    } finally {
      els.ncSubmit.disabled = false;
      updateChatModalChrome();
    }
  }

  function isTeamRosterEditable() {
    return teamModalMode !== 'edit';
  }

  function updateTeamMemberCount() {
    const count = els.teamAgentRows.querySelectorAll('[data-team-agent]').length;
    if (els.ntMemberCount) {
      els.ntMemberCount.textContent = `(${count}/${MAX_TEAM_MEMBERS} · mark one as master / main agent)`;
    }
    if (els.ntAddAgent) {
      els.ntAddAgent.disabled = count >= MAX_TEAM_MEMBERS || !isTeamRosterEditable();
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
    if (opts.chat_id) row.setAttribute('data-chat-id', opts.chat_id);
    row.innerHTML = `
      <div class="team-agent-row-head">
        <label class="team-master-radio" title="The master/main agent coordinates the team">
          <input type="radio" name="teamMaster" value="${escapeHtml(rowId)}">
          <span>Master / main agent</span>
        </label>
        <div class="team-agent-row-actions">
          <button type="button" class="btn ghost icon-btn small" data-duplicate-agent title="Duplicate agent" aria-label="Duplicate agent">⧉</button>
          <button type="button" class="btn ghost small" data-remove-agent>Remove</button>
        </div>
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
      </label>
      <div class="field-row">
        <label class="field">
          <span>Provider template</span>
          <select data-field="provider"></select>
        </label>
        <label class="field">
          <span>Model</span>
          <input data-field="model" maxlength="160" list="modelList" placeholder="Use team default model" autocomplete="off">
        </label>
      </div>
      <details class="model-options agent-model-options">
        <summary>Model options <span class="muted">(thinking level, limits, sampling)</span></summary>
        <div class="field-row">
          <label class="field">
            <span>Thinking level</span>
            <select data-opt="thinking_level">
              <option value="">Inherit / default</option>
              <option value="off">off</option>
              <option value="minimal">minimal</option>
              <option value="low">low</option>
              <option value="medium">medium</option>
              <option value="high">high</option>
              <option value="xhigh">xhigh</option>
              <option value="max">max</option>
            </select>
          </label>
          <label class="field">
            <span>Reasoning capable</span>
            <select data-opt="reasoning">
              <option value="">Inherit / default</option>
              <option value="true">Yes</option>
              <option value="false">No</option>
            </select>
          </label>
          <label class="field">
            <span>Image input</span>
            <select data-opt="supports_images">
              <option value="">Inherit / default</option>
              <option value="true">Supported</option>
              <option value="false">Text only</option>
            </select>
          </label>
        </div>
        <div class="field-row">
          <label class="field">
            <span>Context window (tokens)</span>
            <input data-opt="context_window" type="number" min="1" step="1" placeholder="Inherit / default" autocomplete="off">
          </label>
          <label class="field">
            <span>Max output tokens</span>
            <input data-opt="max_tokens" type="number" min="1" step="1" placeholder="Inherit / default" autocomplete="off">
          </label>
        </div>
        <div class="field-row">
          <label class="field">
            <span>Temperature</span>
            <input data-opt="temperature" type="number" min="0" max="2" step="0.01" placeholder="Inherit / default" autocomplete="off">
          </label>
          <label class="field">
            <span>Top P</span>
            <input data-opt="top_p" type="number" min="0" max="1" step="0.01" placeholder="Inherit / default" autocomplete="off">
          </label>
        </div>
        <label class="field">
          <span>Advanced model JSON (optional)</span>
          <textarea data-opt="extra" rows="2" placeholder='{"thinkingLevelMap": {"off": "off"}}'></textarea>
        </label>
      </details>`;
    els.teamAgentRows.appendChild(row);
    const titleInput = row.querySelector('[data-field="title"]');
    const nameInput = row.querySelector('[data-field="agent_name"]');
    const promptInput = row.querySelector('[data-field="system_prompt"]');
    titleInput.value = opts.title || `Member ${existingCount + 1}`;
    nameInput.value = opts.agent_name || '';
    promptInput.value = opts.system_prompt ?? DEFAULT_MEMBER_PROMPT;
    const rowProvider = row.querySelector('[data-field="provider"]');
    const rowModel = row.querySelector('[data-field="model"]');
    fillProviderSelect(rowProvider, opts.provider || '', true);
    rowModel.value = opts.model || '';
    fillModelOptions(row, null, opts.model_options || {});
    attachModelPicker(rowProvider, rowModel, {
      scope: row,
      prefix: null,
      label: 'Provider / model (this agent)',
      allowEmpty: true,
      emptyLabel: 'Use team default',
    });
    rowModel.addEventListener('change', () => {
      const provider = rowProvider.value || els.ntProvider.value;
      applyModelDefaultsForSelection(row, null, provider, rowModel.value.trim());
      syncModelPickerFor(rowProvider);
    });
    if (opts.master) {
      const radio = row.querySelector('input[name="teamMaster"]');
      radio.checked = true;
    }
    const duplicateBtn = row.querySelector('[data-duplicate-agent]');
    if (!isTeamRosterEditable()) duplicateBtn.disabled = true;
    duplicateBtn.addEventListener('click', () => {
      if (!isTeamRosterEditable()) return;
      duplicateTeamAgentRow(row);
    });
    const removeBtn = row.querySelector('[data-remove-agent]');
    if (!isTeamRosterEditable()) removeBtn.disabled = true;
    removeBtn.addEventListener('click', () => {
      if (!isTeamRosterEditable()) return;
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

  function duplicateTeamAgentRow(row) {
    if (!isTeamRosterEditable()) return null;
    if (els.teamAgentRows.querySelectorAll('[data-team-agent]').length >= MAX_TEAM_MEMBERS) {
      toast(`A team can have at most ${MAX_TEAM_MEMBERS} agents`, 'error');
      return null;
    }
    const field = (name) => row.querySelector(`[data-field="${name}"]`)?.value ?? '';
    const sourceTitle = field('title') || 'Agent';
    const titleSuffix = ' (copy)';
    const maxTitle = 80;
    const title = `${sourceTitle.slice(0, maxTitle - titleSuffix.length)}${titleSuffix}`;
    const copy = addTeamAgentRow({
      title,
      agent_name: field('agent_name'),
      system_prompt: field('system_prompt'),
      provider: row.querySelector('[data-field="provider"]')?.value || '',
      model: field('model'),
    });
    if (!copy) return null;
    row.querySelectorAll('[data-opt]').forEach((control) => {
      const target = copy.querySelector(`[data-opt="${control.dataset.opt}"]`);
      if (target) target.value = control.value;
    });
    const openDetails = row.querySelector('details')?.open;
    const copyDetails = copy.querySelector('details');
    if (openDetails && copyDetails) copyDetails.open = true;
    copy.querySelector('[data-field="title"]')?.focus();
    return copy;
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

  function prepareTeamModalBase() {
    els.newTeamError.classList.add('hidden');
    els.newTeamForm.reset();
    applyTeamManagementToForm(0);
    resetTeamWizard();
    els.ntWorkspace.disabled = false;
    els.ntWorkspace.innerHTML = workspaceOptions();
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
        const st = pickerStateFor(els.ntSkills);
        const selected = [...st.selected];
        if (selected.length) renderSkillsPicker(els.ntSkills, { selectedIds: selected });
        else renderSkillsPicker(els.ntSkills, { preserveSelection: true });
      }
    });
    els.teamAgentRows.innerHTML = '';
    teamAgentRowSeq = 0;
    if (els.ntAddCount) els.ntAddCount.value = '1';
  }

  function updateTeamModalChrome() {
    const editing = teamModalMode === 'edit';
    const duplicate = teamModalMode === 'duplicate';
    if (els.newTeamTitle) {
      els.newTeamTitle.textContent = editing
        ? 'Edit team settings'
        : (duplicate ? 'New team from configuration' : 'New agent team');
    }
    els.ntSubmit.textContent = editing ? 'Save settings' : 'Create team';
    const templateBar = els.newTeamForm.querySelector('.template-bar');
    if (templateBar) templateBar.classList.toggle('hidden', editing);
    const wsRow = els.ntWorkspace.closest('.field-row');
    if (wsRow) wsRow.classList.toggle('hidden', editing);
    els.ntWorkspace.disabled = editing;
    if (els.ntCwdGenerate) els.ntCwdGenerate.classList.toggle('hidden', editing);
    const addControls = els.newTeamForm.querySelector('.team-add-controls');
    if (addControls) addControls.classList.toggle('hidden', editing);
    els.teamAgentRows.querySelectorAll('[data-remove-agent], [data-duplicate-agent]').forEach((btn) => {
      btn.disabled = editing;
    });
    updateTeamMemberCount();
  }

  function openNewTeamModal() {
    teamModalMode = 'create';
    teamModalEditingId = null;
    prepareTeamModalBase();
    const defaults = settingsDefaults();
    const defaultCwd = String(defaults.cwd || '/workspace').replace(/\/+$/, '') || '/';
    const firstExisting = defaultWorkspaceForCwd(defaults.cwd);
    els.ntWorkspace.value = firstExisting ? firstExisting.id : '__new__';
    els.ntCwd.value = defaultCwd === '/workspace' && firstExisting?.cwd
      ? firstExisting.cwd
      : (defaults.cwd || '/workspace');
    fillProviderSelect(els.ntProvider, defaults.provider || '');
    els.ntModel.value = defaults.model || '';
    const ntDefaultTpl = findProviderTemplate(els.ntProvider.value);
    const ntDefaultModel = findProviderModel(ntDefaultTpl, els.ntModel.value);
    fillModelOptions(document, 'nt', (defaults.model_options && Object.keys(defaults.model_options).length)
      ? defaults.model_options
      : (ntDefaultModel && ntDefaultModel.options ? ntDefaultModel.options : {}));
    syncModelPickerFor(els.ntProvider);
    els.ntNetworkPolicy.value = defaults.network_policy || 'allowlist';
    els.ntAllow.value = (defaults.network_allow || []).join('\n');
    updateNewTeamNetworkFields();
    els.ntWorkspaceLabelWrap.classList.toggle('hidden', Boolean(firstExisting));
    els.ntWorkspaceLabel.value = '';
    applyTeamManagementToForm(0);
    applyLimitsToForm('nt', null);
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
    updateTeamModalChrome();
    openModal(els.newTeamModal);
    setTimeout(() => els.ntName.focus(), 30);
  }

  async function loadTeamConfig(teamId) {
    try {
      const data = await api(`/api/teams/${encodeURIComponent(teamId)}`);
      if (data && data.team) return data.team;
    } catch (err) {
      // Fall back to the local state view below.
    }
    const members = state.chats.filter((c) => c.team_id === teamId);
    const master = members.find((m) => m.team_role === 'master') || members[0] || {};
    const ws = workspaceById(master.workspace_id);
    return {
      id: teamId,
      name: master.team_name || 'Agent team',
      workspace_id: master.workspace_id,
      provider: master.provider || '',
      model: master.model || '',
      cwd: master.cwd || ws?.cwd || '',
      network: master.network || { mode: 'allowlist', allow: [] },
      skills: master.skills || [],
      skill_tools: resolvedSkillToolIds(master),
      allow_skill_tools: Boolean(master.allow_skill_tools),
      max_spawned_agents: 0,
      limits: master.limits || {},
      prompt: '',
      agents: members.map((m) => ({
        chat_id: m.id,
        title: m.title,
        agent_name: m.agent_name || '',
        system_prompt: m.system_prompt || '',
        is_master: m.team_role === 'master',
      })),
    };
  }

  function fillTeamModalFromConfig(team) {
    const defaults = settingsDefaults();
    els.ntName.value = team.name || '';
    els.ntWizardTask.value = team.prompt || '';
    els.ntCwd.value = team.cwd || defaults.cwd || '/workspace';
    fillProviderSelect(els.ntProvider, team.provider || defaults.provider || '');
    let model = team.model || '';
    if (team.provider && model.startsWith(`${team.provider}/`)) model = model.slice(team.provider.length + 1);
    els.ntModel.value = model || defaults.model || '';
    const teamTpl = findProviderTemplate(els.ntProvider.value);
    const teamTplModel = findProviderModel(teamTpl, els.ntModel.value);
    const teamOpts = team.model_options && Object.keys(team.model_options).length
      ? team.model_options
      : (teamTplModel && teamTplModel.options ? teamTplModel.options : {});
    fillModelOptions(document, 'nt', teamOpts);
    syncModelPickerFor(els.ntProvider);
    const net = team.network || { mode: defaults.network_policy, allow: defaults.network_allow };
    els.ntNetworkPolicy.value = net.mode || 'allowlist';
    els.ntAllow.value = (net.allow || []).join('\n');
    updateNewTeamNetworkFields();
    const ws = workspaceById(team.workspace_id);
    els.ntWorkspace.value = team.workspace_id || (ws ? ws.id : '__new__');
    els.ntWorkspaceLabelWrap.classList.add('hidden');
    els.ntWorkspaceLabel.value = '';
    const managementEnabled = applyTeamManagementToForm(team.max_spawned_agents);
    applyLimitsToForm('nt', team.limits || null);
    const initialSkills = Array.isArray(team.skills) ? team.skills.slice() : [];
    if (managementEnabled && !initialSkills.includes(TEAM_MANAGEMENT_SKILL_ID)) {
      initialSkills.push(TEAM_MANAGEMENT_SKILL_ID);
    }
    const initialSkillTools = resolvedSkillToolIds({ ...team, skills: initialSkills });
    renderSkillsPicker(els.ntSkills, { selectedIds: initialSkills, toolIds: initialSkillTools });
    fetchSkills().then(() => {
      if (!els.newTeamModal.classList.contains('hidden')) {
        renderSkillsPicker(els.ntSkills, { selectedIds: initialSkills, toolIds: initialSkillTools });
      }
    });
    const agents = Array.isArray(team.agents) ? team.agents.slice(0, MAX_TEAM_MEMBERS) : [];
    agents.forEach((agent, idx) => {
      const sameProvider = !agent.provider || agent.provider === (team.provider || '');
      const sameModel = !agent.model || agent.model === model;
      const agentOpts = agent.model_options && Object.keys(agent.model_options).length
        && JSON.stringify(agent.model_options) !== JSON.stringify(teamOpts)
        ? agent.model_options : null;
      addTeamAgentRow({
        title: agent.title || `Agent ${idx + 1}`,
        agent_name: agent.agent_name || '',
        system_prompt: agent.system_prompt ?? DEFAULT_MEMBER_PROMPT,
        master: Boolean(agent.is_master || agent.role === 'master'),
        chat_id: agent.chat_id || '',
        provider: sameProvider ? '' : (agent.provider || ''),
        model: sameModel ? '' : (agent.model || ''),
        model_options: agentOpts || {},
      });
    });
    if (!els.teamAgentRows.querySelector('input[name="teamMaster"]:checked')) {
      const firstRadio = els.teamAgentRows.querySelector('input[name="teamMaster"]');
      if (firstRadio) firstRadio.checked = true;
    }
    updateTeamMemberCount();
  }

  async function openNewTeamFromConfig(teamId) {
    if (!teamId) return;
    teamModalMode = 'duplicate';
    teamModalEditingId = null;
    prepareTeamModalBase();
    const team = await loadTeamConfig(teamId);
    fillTeamModalFromConfig(team);
    updateTeamModalChrome();
    openModal(els.newTeamModal);
    setTimeout(() => els.ntName.focus(), 30);
  }

  async function openEditTeamSettings(teamId) {
    if (!teamId) return;
    teamModalMode = 'edit';
    teamModalEditingId = teamId;
    prepareTeamModalBase();
    const team = await loadTeamConfig(teamId);
    fillTeamModalFromConfig(team);
    updateTeamModalChrome();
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

  function teamSubmitDefaultLabel() {
    return teamModalMode === 'edit' ? 'Save settings' : 'Create team';
  }

  function resetTeamWizard() {
    els.ntWizardTask.value = '';
    els.ntWizardMaxAgents.value = '4';
    els.ntWizardStatus.classList.add('hidden');
    els.ntWizardStatus.innerHTML = '';
    els.ntWizardError.classList.add('hidden');
    els.ntWizardError.textContent = '';
    els.ntWizardClear.classList.add('hidden');
    els.ntWizardPlan.disabled = false;
    els.ntWizardPlan.textContent = '✨ Plan team';
    els.ntSubmit.textContent = teamSubmitDefaultLabel();
    lastTeamProposalName = '';
  }

  function dismissTeamPlan() {
    els.ntWizardStatus.classList.add('hidden');
    els.ntWizardStatus.innerHTML = '';
    els.ntWizardClear.classList.add('hidden');
    els.ntWizardPlan.textContent = '✨ Plan team';
    els.ntSubmit.textContent = teamSubmitDefaultLabel();
  }

  function teamPlanPermissionChips(network, skillIds, skillToolIds) {
    const mode = network?.mode || 'allowlist';
    const allow = Array.isArray(network?.allow) ? network.allow : [];
    let networkLabel = 'No internet';
    if (mode === 'allowlist') {
      networkLabel = `Allowlist: ${allow.length ? allow.join(', ') : '(no hosts)'}`;
    } else if (mode === 'unrestricted') {
      networkLabel = 'Unrestricted internet';
    }
    const skills = Array.isArray(skillIds) && skillIds.length
      ? skillIds.map((id) => skillLabel(id)).join(', ')
      : 'none';
    const toolSkills = Array.isArray(skillToolIds) && skillToolIds.length
      ? skillToolIds.map((id) => skillLabel(id)).join(', ')
      : '';
    return `<span class="team-wizard-chip">🌐 ${escapeHtml(networkLabel)}</span>
      <span class="team-wizard-chip">🧩 Skills: ${escapeHtml(skills)}</span>
      <span class="team-wizard-chip">${toolSkills ? `⚙ Skill tools: ${escapeHtml(toolSkills)}` : '🔒 Skill tools blocked'}</span>`;
  }

  function applyTeamProposal(proposal, meta = {}) {
    const agents = Array.isArray(proposal.agents) ? proposal.agents.slice(0, MAX_TEAM_MEMBERS) : [];
    if (agents.length) {
      const masterIdx = Math.max(0, agents.findIndex((a) => a && (a.is_master || a.role === 'master')));
      els.teamAgentRows.innerHTML = '';
      teamAgentRowSeq = 0;
      agents.forEach((agent, idx) => {
        const data = agent && typeof agent === 'object' ? agent : {};
        addTeamAgentRow({
          title: data.title || `Agent ${idx + 1}`,
          agent_name: data.agent_name || '',
          system_prompt: data.system_prompt ?? (idx === masterIdx
            ? 'You are the master/main agent. Break the user request into tasks, delegate to teammates using team_message, review their results, and deliver the final answer.'
            : DEFAULT_MEMBER_PROMPT),
          master: idx === masterIdx,
        });
      });
      if (!els.teamAgentRows.querySelector('input[name="teamMaster"]:checked')) {
        const firstRadio = els.teamAgentRows.querySelector('input[name="teamMaster"]');
        if (firstRadio) firstRadio.checked = true;
      }
      updateTeamMemberCount();
    }
    if (proposal.name) {
      const proposedName = String(proposal.name).slice(0, 80);
      if (!els.ntName.value.trim() || els.ntName.value.trim() === lastTeamProposalName) {
        els.ntName.value = proposedName;
      }
      lastTeamProposalName = proposedName;
    }
    if (proposal.network && typeof proposal.network === 'object') {
      const mode = String(proposal.network.mode || 'allowlist');
      els.ntNetworkPolicy.value = ['none', 'allowlist', 'unrestricted'].includes(mode) ? mode : 'allowlist';
      els.ntAllow.value = (Array.isArray(proposal.network.allow) ? proposal.network.allow : []).join('\n');
      updateNewTeamNetworkFields();
    }
    if (Array.isArray(proposal.skills) || Array.isArray(proposal.skill_tools) || typeof proposal.allow_skill_tools === 'boolean') {
      const nextSkills = Array.isArray(proposal.skills) ? proposal.skills : selectedSkillIds(els.ntSkills);
      const nextTools = Array.isArray(proposal.skill_tools)
        ? proposal.skill_tools
        : (proposal.allow_skill_tools === true ? nextSkills : []);
      applySkillSelectionToPicker(els.ntSkills, nextSkills, nextTools);
    }

    const network = (proposal.network && typeof proposal.network === 'object')
      ? proposal.network
      : { mode: els.ntNetworkPolicy.value, allow: splitListInput(els.ntAllow.value) };
    const chosenSkills = Array.isArray(proposal.skills) ? proposal.skills : selectedSkillIds(els.ntSkills);
    const chosenSkillTools = selectedSkillToolIds(els.ntSkills);
    const summary = proposal.summary ? `<div class="team-wizard-summary">${escapeHtml(proposal.summary)}</div>` : '';
    const modelNote = meta.model ? `<span class="muted">Planned with ${escapeHtml(meta.model)}</span>` : '';
    els.ntWizardStatus.innerHTML = `<div class="team-wizard-status-head"><strong>Proposed team ready</strong>${modelNote}</div>
      ${summary}
      <div class="team-wizard-chips">
        <span class="team-wizard-chip">👥 ${agents.length} agent${agents.length === 1 ? '' : 's'}</span>
        ${teamPlanPermissionChips(network, chosenSkills, chosenSkillTools)}
      </div>
      <div class="muted">Review and adapt the name, agents, prompts, skills and permissions below. When you are happy, click <strong>Confirm &amp; create team</strong>.</div>`;
    els.ntWizardStatus.classList.remove('hidden');
    els.ntWizardClear.classList.remove('hidden');
    els.ntSubmit.textContent = teamModalMode === 'edit' ? 'Save settings' : 'Confirm & create team';
  }

  async function planTeamWithWizard() {
    els.ntWizardError.classList.add('hidden');
    els.ntWizardError.textContent = '';
    const task = els.ntWizardTask.value.trim();
    if (!task) {
      els.ntWizardError.textContent = 'Describe the task first so the wizard can propose a team.';
      els.ntWizardError.classList.remove('hidden');
      els.ntWizardTask.focus();
      return;
    }
    const parsedMax = Number.parseInt(els.ntWizardMaxAgents.value, 10);
    const maxAgents = Math.min(MAX_TEAM_MEMBERS, Math.max(2, Number.isFinite(parsedMax) ? parsedMax : 4));
    els.ntWizardMaxAgents.value = String(maxAgents);
    els.ntWizardPlan.disabled = true;
    els.ntWizardPlan.textContent = 'Planning…';
    els.ntSubmit.disabled = true;
    try {
      const result = await api('/api/teams/plan', {
        method: 'POST',
        body: {
          task,
          max_agents: maxAgents,
          provider: els.ntProvider.value.trim() || null,
          model: els.ntModel.value.trim() || null,
          model_options: collectModelOptions(document, 'nt'),
        },
      });
      const proposal = result.proposal || {};
      await fetchSkills();
      applyTeamProposal(proposal, result);
      els.ntWizardPlan.textContent = '✨ Re-plan team';
      const count = Array.isArray(proposal.agents) ? proposal.agents.length : 0;
      toast(`Team proposal ready with ${count} agent${count === 1 ? '' : 's'} — review and confirm`, 'success');
      els.ntWizardStatus.scrollIntoView({ block: 'nearest' });
    } catch (err) {
      els.ntWizardError.textContent = err.message || 'Failed to plan team';
      els.ntWizardError.classList.remove('hidden');
      els.ntWizardPlan.textContent = '✨ Plan team';
    } finally {
      els.ntWizardPlan.disabled = false;
      els.ntSubmit.disabled = false;
    }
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
    let agents;
    try {
      agents = rows.map((row) => ({
        chat_id: row.getAttribute('data-chat-id') || null,
        title: row.querySelector('[data-field="title"]').value.trim(),
        agent_name: row.querySelector('[data-field="agent_name"]').value.trim() || null,
        system_prompt: row.querySelector('[data-field="system_prompt"]').value.trim() || null,
        provider: row.querySelector('[data-field="provider"]').value.trim() || null,
        model: row.querySelector('[data-field="model"]').value.trim() || null,
        model_options: collectModelOptions(row, null),
        is_master: row.querySelector('input[name="teamMaster"]').checked,
      }));
    } catch (err) {
      els.newTeamError.textContent = err.message;
      els.newTeamError.classList.remove('hidden');
      return;
    }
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
    const management = collectTeamManagementSettings();
    const payloadSkills = selectedSkillIds(els.ntSkills);
    if (management.enabled && !payloadSkills.includes(TEAM_MANAGEMENT_SKILL_ID)) {
      payloadSkills.push(TEAM_MANAGEMENT_SKILL_ID);
    }
    const payloadSkillTools = selectedSkillToolIds(els.ntSkills).filter((id) => payloadSkills.includes(id));
    const payload = {
      name,
      workspace_id: workspaceId === '__new__' ? null : workspaceId,
      workspace_label: els.ntWorkspaceLabel.value.trim() || null,
      cwd: els.ntCwd.value.trim(),
      prompt: els.ntWizardTask.value.trim(),
      provider: els.ntProvider.value.trim(),
      model: els.ntModel.value.trim(),
      model_options: collectModelOptions(document, 'nt') || {},
      network: {
        mode: els.ntNetworkPolicy.value,
        allow,
      },
      skills: payloadSkills,
      skill_tools: payloadSkillTools,
      allow_skill_tools: payloadSkillTools.length > 0,
      max_spawned_agents: management.max_spawned_agents,
      limits: collectLimits('nt'),
      agents,
    };
    const editingId = teamModalEditingId;
    els.ntSubmit.disabled = true;
    els.ntSubmit.textContent = editingId ? 'Saving…' : 'Creating team…';
    try {
      if (editingId) {
        await api(`/api/teams/${encodeURIComponent(editingId)}`, { method: 'PATCH', body: payload });
        teamModalEditingId = null;
        teamModalMode = 'create';
        closeModal(els.newTeamModal);
        toast(`Saved settings for team "${name}"`, 'success');
        await new Promise((resolve) => setTimeout(resolve, 350));
        await fetchState();
        renderSidebar();
        renderMain();
        if (selectedId) setTimeout(() => refreshSelectedMessages(selectedId), 250);
      } else {
        const result = await api('/api/teams', { method: 'POST', body: payload });
        closeModal(els.newTeamModal);
        const master = (result.agents || []).find((a) => a.is_master) || (result.agents || [])[0];
        toast(`Team "${name}" created with ${agents.length} agents`, 'success');
        if (master) {
          selectedId = master.chat_id;
          localStorage.setItem('stormo-selected', selectedId);
        }
        currentMessagesRevision = null;
        selectedMessages = [];
        await fetchState();
        if (master) {
          selectChat(master.chat_id, { focusInput: true });
        }
      }
    } catch (err) {
      els.newTeamError.textContent = err.message || (editingId ? 'Failed to save team settings' : 'Failed to create team');
      els.newTeamError.classList.remove('hidden');
    } finally {
      els.ntSubmit.disabled = false;
      updateTeamModalChrome();
    }
  }

  function openAddTeamAgentModal(teamId) {
    const current = selectedChat();
    const resolvedTeamId = teamId || current?.team_id;
    if (!resolvedTeamId) return;
    const members = state.chats.filter((c) => c.team_id === resolvedTeamId);
    if (members.length >= MAX_TEAM_MEMBERS) {
      toast(`A team can have at most ${MAX_TEAM_MEMBERS} agents`, 'error');
      return;
    }
    const teamName = current?.team_name || members[0]?.team_name || 'Team';
    const defaults = settingsDefaults();
    els.addTeamAgentError.classList.add('hidden');
    els.addTeamAgentForm.reset();
    els.daTeamId.value = resolvedTeamId;
    els.daTeamInfo.textContent = `Join "${teamName}" (${members.length}/${MAX_TEAM_MEMBERS} agents) in the same workspace and network policy.`;
    els.daTitle.value = `Member ${members.length + 1}`;
    els.daAgentName.value = '';
    els.daSystemPrompt.value = DEFAULT_MEMBER_PROMPT;
    fillProviderSelect(els.daProvider, defaults.provider || '');
    els.daModel.value = defaults.model || '';
    const daTpl = findProviderTemplate(els.daProvider.value);
    const daTplModel = findProviderModel(daTpl, els.daModel.value);
    fillModelOptions(document, 'da', (defaults.model_options && Object.keys(defaults.model_options).length)
      ? defaults.model_options
      : (daTplModel && daTplModel.options ? daTplModel.options : {}));
    syncModelPickerFor(els.daProvider);
    populateModelInputs();
    sessionSkills = [];
    skillPickerStates.delete(els.daSkills);
    renderSkillsPicker(els.daSkills, {});
    fetchSkills().then(() => {
      if (!els.addTeamAgentModal.classList.contains('hidden')) {
        renderSkillsPicker(els.daSkills, { preserveSelection: true });
      }
    });
    openModal(els.addTeamAgentModal);
    setTimeout(() => {
      els.daTitle.focus();
      els.daTitle.select();
    }, 30);
  }

  async function submitAddTeamAgent(event) {
    event.preventDefault();
    els.addTeamAgentError.classList.add('hidden');
    const teamId = els.daTeamId.value;
    const title = els.daTitle.value.trim();
    if (!teamId) return;
    if (!title) {
      els.addTeamAgentError.textContent = 'Please enter an agent title.';
      els.addTeamAgentError.classList.remove('hidden');
      return;
    }
    let modelOptions;
    try {
      modelOptions = collectModelOptions(document, 'da');
    } catch (err) {
      els.addTeamAgentError.textContent = err.message;
      els.addTeamAgentError.classList.remove('hidden');
      return;
    }
    const payloadSkills = selectedSkillIds(els.daSkills);
    const payloadSkillTools = selectedSkillToolIds(els.daSkills).filter((id) => payloadSkills.includes(id));
    const payload = {
      title,
      agent_name: els.daAgentName.value.trim() || null,
      system_prompt: els.daSystemPrompt.value.trim() || null,
      provider: els.daProvider.value.trim() || null,
      model: els.daModel.value.trim() || null,
      model_options: modelOptions,
      skills: payloadSkills,
      skill_tools: payloadSkillTools,
      allow_skill_tools: payloadSkillTools.length > 0,
    };
    els.daSubmit.disabled = true;
    els.daSubmit.textContent = 'Adding…';
    try {
      const result = await api(`/api/teams/${encodeURIComponent(teamId)}/agents`, {
        method: 'POST',
        body: payload,
      });
      closeModal(els.addTeamAgentModal);
      const agent = result.agent || result;
      toast(`Added "${agent.title || title}" to the team — Pi is starting`, 'success');
      if (agent.chat_id) {
        selectedId = agent.chat_id;
        localStorage.setItem('stormo-selected', selectedId);
        currentMessagesRevision = null;
        selectedMessages = [];
      }
      await new Promise((resolve) => setTimeout(resolve, 600));
      await fetchState();
      if (agent.chat_id) selectChat(agent.chat_id, { focusInput: true });
    } catch (err) {
      els.addTeamAgentError.textContent = err.message || 'Failed to add agent';
      els.addTeamAgentError.classList.remove('hidden');
    } finally {
      els.daSubmit.disabled = false;
      els.daSubmit.textContent = 'Add agent';
    }
  }

  async function removeTeamMember(teamId, chatId) {
    const member = state.chats.find((c) => c.id === chatId);
    if (!member || member.team_id !== teamId) return;
    const others = state.chats.filter((c) => c.team_id === teamId && c.id !== chatId);
    if (!others.length) {
      toast('Cannot remove the last agent from a team; close the chat instead', 'error');
      return;
    }
    const isMaster = member.team_role === 'master';
    const fallbackMaster = others.find((c) => c.team_role === 'master')
      || [...others].sort((a, b) => (a.created_at || 0) - (b.created_at || 0) || String(a.title || '').localeCompare(String(b.title || '')))[0];
    const message = isMaster
      ? `Remove master agent "${member.title}" from the team?\n\n"${fallbackMaster?.title || 'Another member'}" will be promoted to master.`
      : `Remove "${member.title}" from the team and close its agent pane?`;
    if (!confirm(message)) return;
    try {
      const result = await api(`/api/teams/${encodeURIComponent(teamId)}/agents/${encodeURIComponent(chatId)}`, {
        method: 'DELETE',
      });
      // Optimistically apply the removal so the UI reacts immediately while Roost updates.
      state.chats = state.chats.filter((c) => c.id !== chatId);
      if (result.promoted_chat_id) {
        const promoted = state.chats.find((c) => c.id === result.promoted_chat_id);
        if (promoted) promoted.team_role = 'master';
      }
      teamMessages.delete(chatId);
      teamRevisions.delete(chatId);
      teamLoading.delete(chatId);
      const remaining = state.chats.filter((c) => c.team_id === teamId);
      if (!remaining.length) {
        selectedId = null;
        currentMessagesRevision = null;
        selectedMessages = [];
        localStorage.removeItem('stormo-selected');
        renderSidebar();
        renderMain();
      } else if (selectedId === chatId) {
        const next = remaining.find((c) => c.id === result.promoted_chat_id)
          || remaining.find((c) => c.team_role === 'master')
          || remaining[0];
        selectChat(next.id);
      } else {
        renderSidebar();
        renderMain();
      }
      toast(result.promoted
        ? `Removed "${member.title}" and promoted "${result.promoted.agent_name}" to master`
        : `Removed "${member.title}" from the team`, 'success');
      await new Promise((resolve) => setTimeout(resolve, 550));
      await fetchState();
    } catch (err) {
      toast(err.message, 'error');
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
    const skills = selectedSkillIds(els.ncSkills);
    const skillTools = selectedSkillToolIds(els.ncSkills).filter((id) => skills.includes(id));
    return {
      title: els.ncTitle.value.trim(),
      cwd: els.ncCwd.value.trim() || null,
      provider: els.ncProvider.value.trim() || null,
      model: els.ncModel.value.trim() || null,
      model_options: collectModelOptions(document, 'nc') || {},
      agent_name: els.ncAgentName.value.trim() || null,
      system_prompt: els.ncSystemPrompt.value.trim() || null,
      skills,
      skill_tools: skillTools,
      allow_skill_tools: skillTools.length > 0,
      limits: collectLimits('nc'),
      network: {
        mode: els.ncNetworkPolicy.value || 'allowlist',
        allow: splitListInput(els.ncAllow.value),
      },
    };
  }

  function applyChatTemplateToForm(tpl) {
    const d = tpl.data || {};
    if (typeof d.title === 'string') els.ncTitle.value = d.title;
    applyTemplateCwd(els.ncWorkspace, els.ncCwd, d.cwd);
    if (typeof d.provider === 'string') fillProviderSelect(els.ncProvider, d.provider);
    if (typeof d.model === 'string') els.ncModel.value = d.model;
    if (d.model_options && typeof d.model_options === 'object') fillModelOptions(document, 'nc', d.model_options);
    syncModelPickerFor(els.ncProvider);
    if (typeof d.agent_name === 'string') els.ncAgentName.value = d.agent_name;
    if (typeof d.system_prompt === 'string') els.ncSystemPrompt.value = d.system_prompt;
    applyLimitsToForm('nc', d.limits);
    if (d.network && typeof d.network === 'object') {
      els.ncNetworkPolicy.value = d.network.mode || 'allowlist';
      els.ncAllow.value = (Array.isArray(d.network.allow) ? d.network.allow : []).join('\n');
      updateNewChatNetworkFields();
    }
    if (Array.isArray(d.skills) || Array.isArray(d.skill_tools) || typeof d.allow_skill_tools === 'boolean') {
      const nextSkills = Array.isArray(d.skills) ? d.skills : selectedSkillIds(els.ncSkills);
      const nextTools = Array.isArray(d.skill_tools)
        ? d.skill_tools
        : (d.allow_skill_tools === true ? nextSkills : []);
      applySkillSelectionToPicker(els.ncSkills, nextSkills, nextTools);
    }
  }

  function collectTeamTemplateData() {
    const skills = selectedSkillIds(els.ntSkills);
    const skillTools = selectedSkillToolIds(els.ntSkills).filter((id) => skills.includes(id));
    const agents = [...els.teamAgentRows.querySelectorAll('[data-team-agent]')].map((row) => ({
      title: row.querySelector('[data-field="title"]').value.trim(),
      agent_name: row.querySelector('[data-field="agent_name"]').value.trim() || null,
      system_prompt: row.querySelector('[data-field="system_prompt"]').value.trim() || null,
      provider: row.querySelector('[data-field="provider"]').value.trim() || null,
      model: row.querySelector('[data-field="model"]').value.trim() || null,
      model_options: collectModelOptions(row, null),
      is_master: row.querySelector('input[name="teamMaster"]').checked,
    }));
    return {
      name: els.ntName.value.trim(),
      prompt: els.ntWizardTask.value.trim() || null,
      cwd: els.ntCwd.value.trim() || null,
      provider: els.ntProvider.value.trim() || null,
      model: els.ntModel.value.trim() || null,
      model_options: collectModelOptions(document, 'nt') || {},
      network: {
        mode: els.ntNetworkPolicy.value || 'allowlist',
        allow: splitListInput(els.ntAllow.value),
      },
      skills,
      skill_tools: skillTools,
      allow_skill_tools: skillTools.length > 0,
      max_spawned_agents: collectTeamManagementSettings().max_spawned_agents,
      limits: collectLimits('nt'),
      agents,
    };
  }

  function applyTeamTemplateToForm(tpl) {
    const d = tpl.data || {};
    if (typeof d.name === 'string') els.ntName.value = d.name;
    els.ntWizardTask.value = typeof d.prompt === 'string' ? d.prompt : '';
    applyTemplateCwd(els.ntWorkspace, els.ntCwd, d.cwd);
    if (typeof d.provider === 'string') fillProviderSelect(els.ntProvider, d.provider);
    if (typeof d.model === 'string') els.ntModel.value = d.model;
    if (d.model_options && typeof d.model_options === 'object') fillModelOptions(document, 'nt', d.model_options);
    syncModelPickerFor(els.ntProvider);
    const templateManagement = applyTeamManagementToForm(d.max_spawned_agents || 0);
    applyLimitsToForm('nt', d.limits);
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
          provider: data.provider || '',
          model: data.model || '',
          model_options: data.model_options || {},
          master: idx === masterIdx,
        });
      });
      if (!els.teamAgentRows.querySelector('input[name="teamMaster"]:checked')) {
        const firstRadio = els.teamAgentRows.querySelector('input[name="teamMaster"]');
        if (firstRadio) firstRadio.checked = true;
      }
      updateTeamMemberCount();
    }
    if (Array.isArray(d.skills) || Array.isArray(d.skill_tools) || typeof d.allow_skill_tools === 'boolean' || templateManagement) {
      const templateSkills = Array.isArray(d.skills) ? d.skills.slice() : selectedSkillIds(els.ntSkills);
      if (templateManagement && !templateSkills.includes(TEAM_MANAGEMENT_SKILL_ID)) {
        templateSkills.push(TEAM_MANAGEMENT_SKILL_ID);
      }
      const templateTools = Array.isArray(d.skill_tools)
        ? d.skill_tools.slice()
        : (d.allow_skill_tools === true ? templateSkills.slice() : []);
      applySkillSelectionToPicker(els.ntSkills, templateSkills, templateTools);
    }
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
    else {
      applyTeamTemplateToForm(tpl);
      dismissTeamPlan();
    }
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
  function selectedAttr(value, expected) {
    return value === expected ? ' selected' : '';
  }

  function modelOptionSelectHtml(key, label, options) {
    return `<label class="field"><span>${label}</span><select data-opt="${key}">${options}</select></label>`;
  }

  function providerModelRowHtml(model = {}) {
    const o = model.options && typeof model.options === 'object' ? model.options : {};
    const thinking = o.thinking_level || '';
    const reasoning = o.reasoning === true ? 'true' : (o.reasoning === false ? 'false' : '');
    const images = o.supports_images === true ? 'true' : (o.supports_images === false ? 'false' : '');
    const thinkingOptions = ['', 'off', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max']
      .map((v) => `<option value="${v}"${selectedAttr(thinking, v)}>${v || 'Inherit / default'}</option>`).join('');
    const boolOptions = (value) => `<option value=""${selectedAttr(value, '')}>Inherit / default</option>`
      + `<option value="true"${selectedAttr(value, 'true')}>Yes</option>`
      + `<option value="false"${selectedAttr(value, 'false')}>No</option>`;
    return `<div class="provider-model-row" data-provider-model>
      <div class="provider-model-row-head">
        <div class="field-row provider-model-fields">
          <label class="field"><span>Model ID</span><input data-model-field="id" value="${escapeHtml(model.id || '')}" placeholder="e.g. gpt-4.1" autocomplete="off"></label>
          <label class="field"><span>Configuration name</span><input data-model-field="name" value="${escapeHtml(model.name || '')}" placeholder="e.g. Creative, Precise" autocomplete="off"></label>
        </div>
        <div class="provider-model-row-actions">
          <button type="button" class="btn ghost small" data-duplicate-provider-model title="Duplicate this model configuration">⧉ Duplicate</button>
          <button type="button" class="btn ghost small danger" data-remove-provider-model>Remove</button>
        </div>
      </div>
      <details class="model-options">
        <summary>Model options <span class="muted">(thinking, limits, sampling)</span></summary>
        <div class="field-row">
          ${modelOptionSelectHtml('thinking_level', 'Thinking level', thinkingOptions)}
          ${modelOptionSelectHtml('reasoning', 'Reasoning capable', boolOptions(reasoning))}
          ${modelOptionSelectHtml('supports_images', 'Image input', `<option value=""${selectedAttr(images, '')}>Inherit / default</option><option value="true"${selectedAttr(images, 'true')}>Supported</option><option value="false"${selectedAttr(images, 'false')}>Text only</option>`)}
        </div>
        <div class="field-row">
          <label class="field"><span>Context window (tokens)</span><input data-opt="context_window" type="number" min="1" step="1" value="${escapeHtml(o.context_window ?? '')}" placeholder="Default" autocomplete="off"></label>
          <label class="field"><span>Max output tokens</span><input data-opt="max_tokens" type="number" min="1" step="1" value="${escapeHtml(o.max_tokens ?? '')}" placeholder="Default" autocomplete="off"></label>
        </div>
        <div class="field-row">
          <label class="field"><span>Temperature</span><input data-opt="temperature" type="number" min="0" max="2" step="0.01" value="${escapeHtml(o.temperature ?? '')}" placeholder="Default" autocomplete="off"></label>
          <label class="field"><span>Top P</span><input data-opt="top_p" type="number" min="0" max="1" step="0.01" value="${escapeHtml(o.top_p ?? '')}" placeholder="Default" autocomplete="off"></label>
        </div>
        <label class="field"><span>Advanced model JSON (optional)</span><textarea data-opt="extra" rows="2">${escapeHtml(extraJsonFromOptions(o))}</textarea></label>
      </details>
    </div>`;
  }

  function providerCardHtml(p) {
    const apiOptions = ['', 'openai-completions', 'openai-responses', 'anthropic-messages', 'google-generative-ai', 'bedrock-converse-stream', 'mistral-conversations'];
    const api = p.api || '';
    if (api && !apiOptions.includes(api)) apiOptions.push(api);
    const apiHtml = apiOptions.map((v) => `<option value="${escapeHtml(v)}"${selectedAttr(api, v)}>${escapeHtml(v || 'Provider default')}</option>`).join('');
    const envText = Object.entries(p.env || {}).map(([k, v]) => `${k}=${v}`).join('\n');
    const compatText = p.compat && typeof p.compat === 'object' ? JSON.stringify(p.compat, null, 2) : '';
    const models = Array.isArray(p.models) ? p.models : [];
    const viaRelay = p.via_relay !== false;
    return `<div class="provider-card" data-provider-id="${escapeHtml(p.id || '')}">
      <div class="provider-card-head">
        <div><strong>${escapeHtml(p.name || p.id || 'Provider')}</strong> <span class="muted">${escapeHtml(p.id || '')}</span></div>
        <div class="provider-card-actions">
          <button type="button" class="btn primary small" data-save-provider>Save</button>
          <button type="button" class="btn ghost small danger" data-delete-provider>Delete</button>
        </div>
      </div>
      <div class="field-row">
        <label class="field"><span>Display name</span><input data-provider-field="name" value="${escapeHtml(p.name || '')}" placeholder="OpenAI" autocomplete="off"></label>
        <label class="field"><span>Provider ID</span><input data-provider-field="provider" value="${escapeHtml(p.provider || '')}" placeholder="openai" autocomplete="off"></label>
        <label class="field"><span>API type</span><select data-provider-field="api">${apiHtml}</select></label>
      </div>
      <div class="field-row">
        <label class="field"><span>Base URL</span><input data-provider-field="base_url" value="${escapeHtml(p.base_url || '')}" placeholder="https://api.openai.com/v1" autocomplete="off"></label>
        <label class="field"><span>API key / secret</span><input data-provider-field="api_key" value="${escapeHtml(p.api_key || '')}" placeholder="$OPENAI_API_KEY, literal, or !command" autocomplete="off"></label>
      </div>
      <label class="skill-save-check provider-relay-check"><input type="checkbox" data-provider-field="via_relay"${viaRelay ? ' checked' : ''}> Route through internal model-relay (recommended for OpenAI-compatible providers)</label>
      <details class="provider-advanced">
        <summary>Advanced: environment variables, compatibility</summary>
        <div class="field-row">
          <label class="field"><span>Environment variables (KEY=VALUE per line)</span><textarea data-provider-field="env" rows="3" placeholder="AWS_REGION=us-east-1&#10;AWS_BEARER_TOKEN_BEDROCK=...">${escapeHtml(envText)}</textarea></label>
          <label class="field"><span>Provider compatibility JSON (optional)</span><textarea data-provider-field="compat" rows="3" placeholder='{"supportsDeveloperRole": false}'>${escapeHtml(compatText)}</textarea></label>
        </div>
        <span class="help">Bedrock authenticates with AWS credentials from the container environment or the env vars above. OpenAI can use the API key above or OPENAI_API_KEY from .env.</span>
      </details>
      <div class="provider-models-head">
        <span>Models and configurations</span>
        <button type="button" class="btn ghost small" data-add-provider-model>＋ Add model</button>
      </div>
      <span class="help">Tip: add the same Model ID more than once with different Configuration names and options to create reusable presets (e.g. “Creative” vs “Precise”) for different agents and teams.</span>
      <div class="provider-models-list" data-provider-models>
        ${models.map((m) => providerModelRowHtml(m)).join('')}
      </div>
    </div>`;
  }

  function showSettingsError(message) {
    if (!els.settingsError) return;
    els.settingsError.textContent = message || '';
    els.settingsError.classList.toggle('hidden', !message);
  }

  function bindProviderModelRow(row) {
    const removeBtn = row.querySelector('[data-remove-provider-model]');
    if (removeBtn) removeBtn.addEventListener('click', () => row.remove());
    const duplicateBtn = row.querySelector('[data-duplicate-provider-model]');
    if (duplicateBtn) {
      duplicateBtn.addEventListener('click', () => {
        const clone = row.cloneNode(true);
        row.querySelectorAll('[data-model-field], [data-opt]').forEach((control) => {
          const key = control.dataset.modelField
            ? `[data-model-field="${control.dataset.modelField}"]`
            : `[data-opt="${control.dataset.opt}"]`;
          const target = clone.querySelector(key);
          if (target) target.value = control.value;
        });
        const nameInput = clone.querySelector('[data-model-field="name"]');
        if (nameInput) {
          const base = nameInput.value.trim() || 'Configuration';
          nameInput.value = `${base} (copy)`;
        }
        row.after(clone);
        bindProviderModelRow(clone);
        nameInput?.focus();
        nameInput?.select();
      });
    }
  }

  function readProviderCard(card) {
    const field = (name) => card.querySelector(`[data-provider-field="${name}"]`);
    const env = {};
    for (const line of field('env').value.split('\n')) {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith('#')) continue;
      const idx = trimmed.indexOf('=');
      if (idx <= 0) throw new Error('Environment variables must use KEY=VALUE format');
      env[trimmed.slice(0, idx).trim()] = trimmed.slice(idx + 1).trim();
    }
    let compat = null;
    const compatRaw = field('compat').value.trim();
    if (compatRaw) {
      try {
        compat = JSON.parse(compatRaw);
      } catch {
        throw new Error('Provider compatibility JSON is invalid');
      }
      if (!compat || typeof compat !== 'object' || Array.isArray(compat)) {
        throw new Error('Provider compatibility JSON must be an object');
      }
    }
    const models = [...card.querySelectorAll('[data-provider-model]')].map((row) => {
      const id = row.querySelector('[data-model-field="id"]').value.trim();
      const name = row.querySelector('[data-model-field="name"]').value.trim();
      if (!id) return null;
      const options = collectModelOptions(row, null) || {};
      return { id, name: name || null, options };
    }).filter(Boolean);
    return {
      name: field('name').value.trim(),
      provider: field('provider').value.trim(),
      api: field('api').value.trim(),
      base_url: field('base_url').value.trim(),
      api_key: field('api_key').value.trim(),
      via_relay: Boolean(field('via_relay').checked),
      env,
      compat: compat || null,
      models,
    };
  }

  async function saveProviderCard(card) {
    showSettingsError('');
    const id = card.getAttribute('data-provider-id');
    if (!id) return;
    let payload;
    try {
      payload = readProviderCard(card);
    } catch (err) {
      showSettingsError(err.message);
      return;
    }
    const saveBtn = card.querySelector('[data-save-provider]');
    if (saveBtn) { saveBtn.disabled = true; saveBtn.textContent = 'Saving…'; }
    try {
      await api(`/api/providers/${encodeURIComponent(id)}`, { method: 'PUT', body: payload });
      await fetchModels();
      renderSettingsProvidersList();
      fillSettingsForm();
      toast(`Saved provider template "${payload.name || id}"`, 'success');
    } catch (err) {
      showSettingsError(err.message || 'Failed to save provider template');
    } finally {
      if (saveBtn) { saveBtn.disabled = false; saveBtn.textContent = 'Save'; }
    }
  }

  async function deleteProviderCard(card) {
    const id = card.getAttribute('data-provider-id');
    if (!id) return;
    const name = card.querySelector('[data-provider-field="name"]')?.value.trim() || id;
    if (!confirm(`Delete provider template "${name}"? Agents using it will need another provider template.`)) return;
    showSettingsError('');
    try {
      await api(`/api/providers/${encodeURIComponent(id)}`, { method: 'DELETE' });
      await fetchModels();
      renderSettingsProvidersList();
      fillSettingsForm();
      toast(`Deleted provider template "${name}"`, 'success');
    } catch (err) {
      showSettingsError(err.message || 'Failed to delete provider template');
    }
  }

  async function addProviderTemplate() {
    showSettingsError('');
    const suffix = Date.now().toString(36).slice(-5);
    try {
      const providerId = `custom-${suffix}`;
      await api('/api/providers', {
        method: 'POST',
        body: {
          name: 'New provider',
          provider: providerId,
          api: 'openai-completions',
          base_url: '',
          api_key: '',
          via_relay: true,
          models: [],
        },
      });
      await fetchModels();
      renderSettingsProvidersList();
      fillSettingsForm();
      toast('Added provider template — edit it and click Save', 'success');
    } catch (err) {
      showSettingsError(err.message || 'Failed to add provider template');
    }
  }

  function renderSettingsProvidersList() {
    if (!els.settingsProvidersList) return;
    const list = providerTemplates();
    if (!list.length) {
      els.settingsProvidersList.innerHTML = '<span class="skill-empty">No provider templates. Add one to configure Ollama, OpenAI, Bedrock or a custom endpoint.</span>';
      return;
    }
    els.settingsProvidersList.innerHTML = list.map(providerCardHtml).join('');
    els.settingsProvidersList.querySelectorAll('.provider-card').forEach((card) => {
      card.querySelectorAll('[data-provider-model]').forEach(bindProviderModelRow);
      const addModelBtn = card.querySelector('[data-add-provider-model]');
      if (addModelBtn) {
        addModelBtn.addEventListener('click', () => {
          const listEl = card.querySelector('[data-provider-models]');
          if (!listEl) return;
          const wrapper = document.createElement('div');
          wrapper.innerHTML = providerModelRowHtml({});
          const row = wrapper.firstElementChild;
          listEl.appendChild(row);
          bindProviderModelRow(row);
          row.querySelector('[data-model-field="id"]')?.focus();
        });
      }
      card.querySelector('[data-save-provider]')?.addEventListener('click', () => saveProviderCard(card));
      card.querySelector('[data-delete-provider]')?.addEventListener('click', () => deleteProviderCard(card));
    });
  }

  function updateSettingsNetworkFields() {
    els.settingsAllowWrap.classList.toggle('hidden', els.settingsNetworkPolicy.value !== 'allowlist');
  }

  function fillSettingsForm() {
    const d = settingsDefaults();
    fillProviderSelect(els.settingsProvider, d.provider || '');
    els.settingsModel.value = d.model || '';
    const tpl = findProviderTemplate(els.settingsProvider.value);
    const tplModel = findProviderModel(tpl, els.settingsModel.value);
    const opts = d.model_options && Object.keys(d.model_options).length
      ? d.model_options
      : (tplModel && tplModel.options ? tplModel.options : {});
    fillModelOptions(document, 'settings', opts);
    syncModelPickerFor(els.settingsProvider);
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
        <button type="button" class="btn ghost small danger" data-skill-delete="${escapeHtml(skill.id)}" title="Delete skill from user library">Delete</button>
      </div>`).join('');
  }

  async function openSettingsModal() {
    els.settingsError.classList.add('hidden');
    els.settingsSkillStatus.textContent = '';
    populateModelInputs();
    fillSettingsForm();
    renderSettingsProvidersList();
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
          model_options: collectModelOptions(document, 'settings') || {},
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
        localStorage.setItem('stormo-archived-open', archivedExpanded ? '1' : '0');
        renderSidebar();
        return;
      }
      const toggle = event.target.closest('[data-ws-toggle]');
      if (toggle) {
        const ws = toggle.getAttribute('data-ws-toggle');
        if (collapsedWorkspaces.has(ws)) collapsedWorkspaces.delete(ws);
        else collapsedWorkspaces.add(ws);
        localStorage.setItem('stormo-collapsed', JSON.stringify([...collapsedWorkspaces]));
        renderSidebar();
        return;
      }
      const collapseBtn = event.target.closest('[data-team-collapse]');
      if (collapseBtn) {
        event.preventDefault();
        event.stopPropagation();
        const teamId = collapseBtn.getAttribute('data-team-collapse');
        if (collapsedTeams.has(teamId)) collapsedTeams.delete(teamId);
        else collapsedTeams.add(teamId);
        localStorage.setItem('stormo-collapsed-teams', JSON.stringify([...collapsedTeams]));
        renderSidebar();
        return;
      }
      const teamRow = event.target.closest('[data-team-id]');
      if (teamRow) {
        selectTeam(teamRow.getAttribute('data-team-id'));
        return;
      }
      const row = event.target.closest('[data-chat-id]');
      if (row) {
        selectChat(row.getAttribute('data-chat-id'));
      }
    });
    els.chatList.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      const teamRow = event.target.closest('[data-team-id]');
      if (teamRow && !event.target.closest('button')) {
        event.preventDefault();
        selectTeam(teamRow.getAttribute('data-team-id'));
        return;
      }
      const row = event.target.closest('[data-chat-id]');
      if (row) {
        event.preventDefault();
        selectChat(row.getAttribute('data-chat-id'));
      }
    });
    els.chatList.addEventListener('contextmenu', (event) => {
      const teamRow = event.target.closest('.team-row[data-team-id]');
      if (teamRow) {
        event.preventDefault();
        closeWorkspaceMenu();
        openChatMenu({ type: 'team', id: teamRow.getAttribute('data-team-id') }, event.clientX, event.clientY);
        return;
      }
      const chatRow = event.target.closest('[data-chat-id]');
      if (chatRow) {
        event.preventDefault();
        closeWorkspaceMenu();
        openChatMenu({ type: 'chat', id: chatRow.getAttribute('data-chat-id') }, event.clientX, event.clientY);
        return;
      }
      const groupEl = event.target.closest('.workspace-group');
      if (!groupEl) return;
      const wsId = groupEl.getAttribute('data-ws');
      const ws = workspaceById(wsId);
      if (!ws) return;
      event.preventDefault();
      closeChatMenu();
      openWorkspaceMenu(ws, event.clientX, event.clientY);
    });
    els.chatList.addEventListener('scroll', () => {
      closeWorkspaceMenu();
      closeChatMenu();
    }, true);
    window.addEventListener('resize', () => {
      closeWorkspaceMenu();
      closeChatMenu();
    });
    els.workspaceMenu.addEventListener('click', (event) => {
      const item = event.target.closest('[data-ws-action]');
      if (!item) return;
      event.preventDefault();
      performWorkspaceAction(item.getAttribute('data-ws-action'));
    });
    els.chatMenu.addEventListener('click', (event) => {
      const wsItem = event.target.closest('[data-ws-action]');
      if (wsItem && !wsItem.disabled) {
        event.preventDefault();
        const wsId = contextMenuChatWorkspaceId;
        closeChatMenu();
        performWorkspaceAction(wsItem.getAttribute('data-ws-action'), wsId);
        return;
      }
      const item = event.target.closest('[data-chat-action]');
      if (!item || item.disabled) return;
      event.preventDefault();
      performChatAction(item.getAttribute('data-chat-action'));
    });
    els.usageRange.addEventListener('change', loadUsage);
    els.usageRefreshBtn.addEventListener('click', loadUsage);
    els.usageExportCsv.addEventListener('click', exportUsageCsv);
    els.usageExportJson.addEventListener('click', exportUsageJson);
    els.usageBackBtn.addEventListener('click', () => {
      if (usageTarget && usageTarget.scope !== 'workspace') {
        openUsageModal(usageTarget.workspaceId, 'workspace', null, true);
      }
    });
    els.usageTeamsBody.addEventListener('click', (event) => {
      const row = event.target.closest('[data-usage-team]');
      if (!row || !usageTarget) return;
      const teamId = row.getAttribute('data-usage-team');
      if (teamId) openUsageModal(usageTarget.workspaceId, 'team', teamId, true);
    });
    els.usageAgentsBody.addEventListener('click', (event) => {
      const row = event.target.closest('[data-usage-agent]');
      if (!row || !usageTarget) return;
      const chatId = row.getAttribute('data-usage-agent');
      if (chatId) openUsageModal(usageTarget.workspaceId, 'agent', chatId, true);
    });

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
    els.messageInput.addEventListener('input', () => {
      autoGrowTextarea();
      messageHistoryNav.index = -1;
      messageHistoryNav.draft = '';
    });
    els.messageInput.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
        event.preventDefault();
        sendMessage(els.messageInput.value);
        return;
      }
      if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
      if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey || event.isComposing) return;
      navigateMessageHistory(event);
    });
    els.pauseBtn.addEventListener('click', pauseChat);
    els.cancelBtn.addEventListener('click', cancelChat);

    document.addEventListener('toggle', (event) => {
      const target = event.target;
      if (target?.tagName === 'DETAILS' && target.open) hydrateLazyText(target);
    }, true);
    els.messages.addEventListener('click', (event) => {
      if (event.target.closest('[data-load-earlier]')) {
        const chat = selectedChat();
        if (chat && !isTeamView(chat)) {
          expandMessageWindow(els.messages, chat, selectedMessages, { compact: false });
          messagesFollowing = false;
          updateGoToBottomButton();
        }
        return;
      }
      if (event.target.closest('[data-copy-msg]')) {
        handleCopyMessage(event);
        return;
      }
      const quick = event.target.closest('[data-quick]');
      if (quick) {
        sendMessage(quick.getAttribute('data-quick'));
      }
    });
    els.messages.addEventListener('scroll', () => {
      messagesFollowing = isScrolledToBottom(els.messages);
      updateGoToBottomButton();
    }, { passive: true });
    if (els.goToBottomBtn) {
      els.goToBottomBtn.addEventListener('click', () => {
        scrollMessagesToBottom();
      });
    }

    els.keyBar.addEventListener('click', (event) => {
      const btn = event.target.closest('[data-key]');
      if (btn) sendKeys(btn.getAttribute('data-key'));
    });
    $('keyBarTerminal').addEventListener('click', openTerminalModal);

    document.addEventListener('visibilitychange', () => {
      if (document.hidden) return;
      const chat = selectedChat();
      if (chat && !isTeamView(chat)) fetchLiveTerminal();
    });
    els.renderModeBtn.addEventListener('click', () => {
      const chat = selectedChat();
      if (chat) toggleChatRenderMode(chat.id);
    });
    const filesBtn = $('filesBtn');
    if (filesBtn) filesBtn.addEventListener('click', toggleFilesDrawer);
    if (els.filesCloseBtn) els.filesCloseBtn.addEventListener('click', closeFilesDrawer);
    if (els.filesRefreshBtn) els.filesRefreshBtn.addEventListener('click', () => loadChatFiles(filesPath, { quiet: true }));
    if (els.filesArchiveBtn) els.filesArchiveBtn.addEventListener('click', () => triggerFilesArchive(filesPath));
    if (els.filesBreadcrumb) {
      els.filesBreadcrumb.addEventListener('click', (event) => {
        const btn = event.target.closest('[data-files-dir]');
        if (btn) loadChatFiles(btn.getAttribute('data-files-dir') || '');
      });
    }
    if (els.filesList) {
      els.filesList.addEventListener('click', (event) => {
        const previewBtn = event.target.closest('[data-files-preview]');
        if (previewBtn) {
          event.preventDefault();
          event.stopPropagation();
          const path = previewBtn.getAttribute('data-files-preview') || '';
          const row = previewBtn.closest('.file-row');
          const name = row?.querySelector('.file-row-name')?.textContent || path.split('/').pop() || '';
          openFilePreview(path, name);
          return;
        }
        const zipBtn = event.target.closest('[data-files-zip]');
        if (zipBtn) {
          event.preventDefault();
          event.stopPropagation();
          triggerFilesArchive(zipBtn.getAttribute('data-files-zip') || '');
          return;
        }
        if (event.target.closest('a')) return;
        const dirRow = event.target.closest('[data-files-dir]');
        if (dirRow) loadChatFiles(dirRow.getAttribute('data-files-dir') || '');
      });
      els.filesList.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        if (event.target.closest('a,button')) return;
        const dirRow = event.target.closest('[data-files-dir]');
        if (!dirRow) return;
        event.preventDefault();
        loadChatFiles(dirRow.getAttribute('data-files-dir') || '');
      });
    }
    $('networkBtn').addEventListener('click', openNetworkModal);
    $('terminalBtn').addEventListener('click', openTerminalModal);
    $('renameBtn').addEventListener('click', openRenameModal);
    $('deleteBtn').addEventListener('click', deleteSelectedChat);

    // Modal close handlers
    document.addEventListener('click', (event) => {
      if (!event.target.closest('#workspaceMenu') && !event.target.closest('[data-ws-menu]')) {
        closeWorkspaceMenu();
      }
      if (!event.target.closest('#chatMenu')) {
        closeChatMenu();
      }
      const closer = event.target.closest('[data-close]');
      if (closer) {
        const target = $(closer.getAttribute('data-close'));
        if (target) {
          closeModal(target);
          if (target === els.usageModal) {
            usageTarget = null;
            usageData = null;
            usageRequestSeq += 1;
          }
        }
        return;
      }
      // Intentionally do NOT close modals on backdrop clicks: a drag/selection started
      // inside the dialog can end outside the window and synthesize a click on the
      // backdrop. Closing requires an explicit close/cancel/submit button (or Escape).
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        if (els.filesDrawer && !els.filesDrawer.classList.contains('hidden')) {
          closeFilesDrawer();
          return;
        }
        if (!els.workspaceMenu.classList.contains('hidden')) {
          closeWorkspaceMenu();
          return;
        }
        if (!els.chatMenu.classList.contains('hidden')) {
          closeChatMenu();
          return;
        }
        if (!els.usageModal.classList.contains('hidden') || !els.networkModal.classList.contains('hidden') || !els.terminalModal.classList.contains('hidden')
          || !els.newChatModal.classList.contains('hidden') || !els.newTeamModal.classList.contains('hidden')
          || !els.addTeamAgentModal.classList.contains('hidden')
          || !els.filePreviewModal.classList.contains('hidden')
          || !els.renameModal.classList.contains('hidden') || !els.settingsModal.classList.contains('hidden')) {
          closeAllModals();
        } else if (selectedId) {
          document.body.classList.add('sidebar-open');
        }
      }
    });

    els.newChatForm.addEventListener('submit', submitNewChat);
    if (els.ncCwdGenerate) {
      els.ncCwdGenerate.addEventListener('click', () => generateWorkspacePathForForm('nc'));
    }
    els.ncWorkspace.addEventListener('change', updateNewChatWorkspaceFields);
    els.ncCwd.addEventListener('input', () => maybePromoteCwdToNewWorkspace('nc'));
    els.ncNetworkPolicy.addEventListener('change', updateNewChatNetworkFields);

    bindSkillPicker(els.ncSkills);
    bindSkillPicker(els.ntSkills);
    bindSkillPicker(els.daSkills);

    els.newTeamForm.addEventListener('submit', submitNewTeam);
    if (els.ntEnableTeamManagement) {
      els.ntEnableTeamManagement.addEventListener('change', async () => {
        updateTeamManagementControls();
        if (els.ntEnableTeamManagement.checked) {
          await fetchSkills();
          setTeamManagementSkillSelected(true);
        } else {
          setTeamManagementSkillSelected(false);
        }
      });
    }
    if (els.ntMaxSpawnedAgents) {
      els.ntMaxSpawnedAgents.addEventListener('change', () => {
        const parsed = Number.parseInt(els.ntMaxSpawnedAgents.value, 10);
        const limit = Math.min(MAX_TEAM_MEMBERS, Math.max(1, Number.isFinite(parsed) ? parsed : 4));
        els.ntMaxSpawnedAgents.value = String(limit);
      });
    }
    els.addTeamAgentForm.addEventListener('submit', submitAddTeamAgent);
    els.ntWizardPlan.addEventListener('click', planTeamWithWizard);
    els.ntWizardClear.addEventListener('click', dismissTeamPlan);
    els.ntWizardTask.addEventListener('keydown', (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
        event.preventDefault();
        planTeamWithWizard();
      }
    });
    els.ntWizardMaxAgents.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') {
        event.preventDefault();
        planTeamWithWizard();
      }
    });
    if (els.ntCwdGenerate) {
      els.ntCwdGenerate.addEventListener('click', () => generateWorkspacePathForForm('nt'));
    }
    els.ntWorkspace.addEventListener('change', updateNewTeamWorkspaceFields);
    els.ntCwd.addEventListener('input', () => maybePromoteCwdToNewWorkspace('nt'));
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
      if (event.target.closest('[data-team-add-agent]')) {
        openAddTeamAgentModal(chat.team_id);
        return;
      }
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
      if (event.target.closest('[data-team-birds]')) {
        layout.birds = !layout.birds;
        if (layout.birds) layout.maximized = null;
        saveTeamLayout(chat.team_id, layout);
        renderTeamView(chat);
        return;
      }
      const arrangementBtn = event.target.closest('[data-team-arrangement]');
      if (arrangementBtn) {
        const arrangement = arrangementBtn.getAttribute('data-team-arrangement');
        if (!TEAM_ARRANGEMENTS.includes(arrangement)) return;
        if (arrangement === 'custom') {
          openCustomGridModal(chat);
          return;
        }
        layout.arrangement = arrangement;
        layout.maximized = null;
        layout.birds = false;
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
    els.teamPanes.addEventListener('pointerdown', (event) => {
      if (event.button !== undefined && event.button !== 0) return;
      const splitter = event.target.closest('[data-team-resize]');
      if (splitter) {
        beginLeadSplitterDrag(event, splitter.getAttribute('data-team-resize'));
        return;
      }
      const customSplit = event.target.closest('[data-custom-split]');
      if (customSplit) {
        beginCustomSplitterDrag(event, customSplit);
        return;
      }
      const paneResize = event.target.closest('[data-team-resize-pane]');
      if (paneResize) {
        beginPaneResizeDrag(event, paneResize);
      }
    });
    els.birdsView.addEventListener('click', (event) => {
      const node = event.target.closest('[data-bird-node]');
      if (!node) return;
      const id = node.getAttribute('data-bird-node');
      const chat = selectedChat();
      if (!id || !chat?.team_id) return;
      const layout = teamLayout(chat.team_id, teamMembersFor(chat));
      layout.birds = false;
      layout.maximized = null;
      saveTeamLayout(chat.team_id, layout);
      if (id !== selectedId && state.chats.some((c) => c.id === id)) selectChat(id);
      else renderTeamView(selectedChat());
    });
    els.birdsView.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      const node = event.target.closest('[data-bird-node]');
      if (!node) return;
      event.preventDefault();
      node.click();
    });
    els.teamPanes.addEventListener('click', (event) => {
      if (event.target.closest('[data-load-earlier]')) {
        const chat = selectedChat();
        const pane = event.target.closest('[data-team-pane]');
        const id = pane?.getAttribute('data-team-pane');
        const member = id ? state.chats.find((c) => c.id === id) : null;
        const body = pane?.querySelector('.team-pane-body');
        if (chat?.team_id && member && body) {
          const messages = teamMessages.get(member.id) || [];
          expandMessageWindow(body, member, messages, { compact: true });
          teamPaneScrollState.set(member.id, { following: false, scrollTop: body.scrollTop });
          updateTeamPaneBottomButton(pane, member.id);
        }
        return;
      }
      if (event.target.closest('[data-copy-msg]')) {
        handleCopyMessage(event);
        return;
      }
      const chat = selectedChat();
      if (!chat?.team_id) return;
      const removeBtn = event.target.closest('[data-team-remove]');
      if (removeBtn) {
        const id = removeBtn.getAttribute('data-team-remove');
        if (id) removeTeamMember(chat.team_id, id);
        return;
      }
      const bottomBtn = event.target.closest('[data-team-bottom]');
      if (bottomBtn) {
        const id = bottomBtn.getAttribute('data-team-bottom');
        const paneEl = bottomBtn.closest('[data-team-pane]');
        const body = paneEl?.querySelector('.team-pane-body');
        if (paneEl && body) {
          body.scrollTop = body.scrollHeight;
          teamPaneScrollState.set(id, { following: true, scrollTop: body.scrollTop });
          updateTeamPaneBottomButton(paneEl, id);
        }
        return;
      }
      const renderBtn = event.target.closest('[data-render-toggle]');
      if (renderBtn) {
        const id = renderBtn.getAttribute('data-render-toggle');
        if (id) toggleChatRenderMode(id);
        return;
      }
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
    els.teamPanes.addEventListener('scroll', (event) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      rememberTeamScrollerScroll(target);
      const body = target.closest('.team-pane-body');
      const paneEl = body?.closest('[data-team-pane]');
      if (!body || !paneEl) return;
      const id = paneEl.getAttribute('data-team-pane');
      if (!id) return;
      const state = teamPaneScrollState.get(id) || { following: true, scrollTop: 0 };
      state.following = isPaneScrolledToBottom(body);
      state.scrollTop = body.scrollTop;
      teamPaneScrollState.set(id, state);
      updateTeamPaneBottomButton(paneEl, id);
    }, true);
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
      if (layoutResizeActive) {
        event.preventDefault();
        return;
      }
      if (event.target.closest('button,a,input,textarea,summary,pre,img,[data-team-resize],[data-team-resize-pane],[data-custom-split]')) {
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
      let vertical;
      if (target.closest('.team-side-col')) vertical = true;
      else if (target.closest('.team-top-strip')) vertical = false;
      else vertical = rect.width >= 520 || window.matchMedia('(max-width: 720px)').matches;
      const place = vertical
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

    // Custom grid editor modal
    if (els.cgCols) {
      els.cgCols.addEventListener('change', () => {
        if (!customGridDraft) return;
        resizeCustomGridDraft(customGridDraft.rows, els.cgCols.value);
        renderCustomGridModal();
      });
    }
    if (els.cgRows) {
      els.cgRows.addEventListener('change', () => {
        if (!customGridDraft) return;
        resizeCustomGridDraft(els.cgRows.value, customGridDraft.cols);
        renderCustomGridModal();
      });
    }
    if (els.cgPalette) {
      els.cgPalette.addEventListener('click', (event) => {
        const btn = event.target.closest('[data-cg-pick]');
        if (!btn || !customGridDraft) return;
        const pick = btn.getAttribute('data-cg-pick');
        if (pick === '__erase__') {
          customGridDraft.eraser = true;
        } else {
          customGridDraft.eraser = false;
          customGridDraft.selected = pick;
        }
        renderCustomGridModal();
      });
    }
    if (els.cgBoard) {
      els.cgBoard.addEventListener('pointerdown', (event) => {
        if (event.button !== undefined && event.button !== 0) return;
        const cell = event.target.closest('[data-cg-r]');
        if (!cell) return;
        event.preventDefault();
        customGridPainting = true;
        paintCustomGridCell(Number(cell.dataset.cgR), Number(cell.dataset.cgC));
      });
      els.cgBoard.addEventListener('pointerover', (event) => {
        if (!customGridPainting) return;
        const cell = event.target.closest('[data-cg-r]');
        if (!cell) return;
        paintCustomGridCell(Number(cell.dataset.cgR), Number(cell.dataset.cgC));
      });
      window.addEventListener('pointerup', () => { customGridPainting = false; });
      window.addEventListener('pointercancel', () => { customGridPainting = false; });
    }
    if (els.cgAuto) els.cgAuto.addEventListener('click', autoPlaceCustomDraft);
    if (els.cgClear) {
      els.cgClear.addEventListener('click', () => {
        if (!customGridDraft) return;
        customGridDraft.cells = Array.from({ length: customGridDraft.rows }, () => Array(customGridDraft.cols).fill(null));
        renderCustomGridBoard();
      });
    }
    if (els.cgSave) els.cgSave.addEventListener('click', applyCustomGridDraft);

    let teamLayoutRedrawRaf = null;
    window.addEventListener('resize', () => {
      cancelAnimationFrame(teamLayoutRedrawRaf);
      teamLayoutRedrawRaf = requestAnimationFrame(() => {
        const chat = selectedChat();
        if (!chat?.team_id) return;
        if (!els.birdsView.classList.contains('hidden')) drawBirdEdges(chat.team_id);
        positionCustomGridSplitters();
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
    if (els.settingsAddProvider) els.settingsAddProvider.addEventListener('click', addProviderTemplate);
    for (const prefix of ['nc', 'nt', 'da', 'settings']) {
      const providerEl = $(`${prefix}Provider`);
      const modelEl = $(`${prefix}Model`);
      if (modelEl) {
        modelEl.addEventListener('change', () => {
          applyModelDefaultsForSelection(document, prefix, providerEl ? providerEl.value : '', modelEl.value.trim());
        });
      }
    }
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
    initModelPickers();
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
