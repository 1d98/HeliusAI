import { useCallback } from 'react';
import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export type Locale = 'en' | 'ru';
export const SUPPORTED_LOCALES: Locale[] = ['en', 'ru'];
export const DEFAULT_LOCALE: Locale = 'en';

export type TranslationKey = string;

export interface LocaleState {
  locale: Locale;
  setLocale: (locale: Locale) => void;
}

export const useLocale = create<LocaleState>()(
  persist(
    (set) => ({
      locale: DEFAULT_LOCALE,
      setLocale: (locale) => set({ locale }),
    }),
    {
      name: 'heliusai-locale',
      partialize: (s) => ({ locale: s.locale }),
    },
  ),
);

type Vars = Record<string, string | number>;

interface Dict {
  [key: string]: string;
}

const EN: Dict = {
  'common.save': 'Save',
  'common.cancel': 'Cancel',
  'common.close': 'Close',
  'common.search': 'Search',
  'common.skip': 'Skip',
  'common.back': 'Back',
  'common.next': 'Next',
  'common.done': 'Done',
  'common.error': 'Error',
  'common.thinking': 'Thinking',
  'common.models': 'Models',
  'common.settings': 'Settings',
  'common.dragFiles': 'Drag files',
  'common.chat': 'Chat',
  'common.archived': 'Archived',
  'common.pinned': 'Pinned',
  'common.recent': 'Recent',
  'common.askModel': 'Ask the model',
  'common.stop': 'Stop',
  'common.more': 'More',
  'common.edit': 'Edit',
  'common.copy': 'Copy',
  'common.copied': 'Copied',
  'common.exported': 'Exported',
  'common.exportFailed': 'Export failed',
  'common.delete': 'Delete',
  'common.load': 'Load',
  'common.session': 'Session',
  'common.unnamedSession': 'Untitled chat',
  'common.unreachable': 'Unreachable',
  'common.offline': 'offline',
  'common.starting': 'Starting…',
  'common.modelIsThinking': 'Model is thinking…',
  'common.loading': 'Loading…',
  'time.now': 'now',
  'time.minutes': '{{count}}m',
  'time.hours': '{{count}}h',
  'time.days': '{{count}}d',
  'session.rename': 'Rename',
  'session.pin': 'Pin',
  'session.unpin': 'Unpin',
  'session.archive': 'Archive',
  'session.unarchive': 'Unarchive',
  'session.copyId': 'Copy ID',
  'session.delete': 'Delete',
  'session.actions': 'Session actions',

  'chat.metricsTps': '{{value}} tok/s',
  'chat.metricsSeconds': '{{value}}s',
  'chat.metricsTokens': '{{value}} tokens',
  'chat.metricsPrompt': '{{value}} prompt',
  'chat.metricsTpsUnit': 'tok/s',
  'chat.metricsSecondsUnit': 's',
  'chat.metricsTokensUnit': 'tokens',
  'chat.metricsPromptUnit': 'prompt',
  'chat.usedTools_one': 'Used 1 tool',
  'chat.usedTools_other': 'Used {{count}} tools',
  'chat.usedTools_few': 'Used {{count}} tools',
  'chat.usedTools_many': 'Used {{count}} tools',
  'chat.welcome': 'Send a message to start a conversation',
  'chat.empty': 'Select a chat from the sidebar',
  'chat.emptyAction': 'Select a chat from the sidebar, or click + New chat to start.',
  'chat.error': 'Chat error',
  'chat.placeholder': 'Send a message…',
  'chat.regenerate': 'Regenerate',
  'chat.stop': 'Stop generation',
  'chat.copyMessage': 'Copy message',
  'chat.regenerateResponse': 'Regenerate response',
  'chat.copyLast': 'Copy last assistant message',
  'chat.input.placeholder': 'Type a message… (Enter to send, Shift+Enter for newline)',
  'chat.input.send': 'Send',
  'chat.input.sendTitle': 'Send message',
  'chat.input.stopTitle': 'Stop generation',
  'chat.input.attach': 'Attach files',
  'chat.input.hintEnter': 'to send',
  'chat.input.hintShift': 'for newline',

  'sidecar.readyOnPort': 'Model loaded on port {{value}}',
  'sidecar.idle': 'Idle',
  'sidecar.ready': 'Ready',
  'sidecar.starting': 'Loading',
  'sidecar.error': 'Error',
  'sidecar.failed': 'Sidecar failed',
  'sidecar.loading': 'Loading…',
  'sidecar.startModel': 'Loading model…',
  'sidecar.ollamaUnreachable': 'Ollama unreachable',
  'sidecar.ollamaDown': 'Ollama unreachable — start ollama serve',
  'sidecar.ollamaOffline': 'Ollama is not running',

  'tt.search': 'Search',
  'tt.hideSidebar': 'Hide sidebar',
  'tt.showSidebar': 'Show sidebar',
  'tt.theme': 'Theme',
  'tt.model': 'Model',
  'tt.provider': 'Provider',
  'tt.language': 'Language',
  'tt.export': 'Export',

  'theme.light': 'Light',
  'theme.dark': 'Dark',
  'theme.system': 'System',

  'models.title': 'Models',
  'models.subtitle': 'Manage downloaded models and browse the Hugging Face catalog',
  'models.library': 'Library',
  'models.browse': 'Browse',
  'models.download': 'Download',
  'models.delete': 'Delete',
  'models.quantization': 'Quantization',
  'models.size': 'Size',
  'models.noModels': 'No models yet',
  'models.scan': 'Rescan',
  'models.scanDir': 'Scan directory',
  'models.scanning': 'Scanning…',
  'models.dropFiles': 'Drop files to attach',
  'models.browseHF': 'Browse Hugging Face',
  'models.searchHF': 'Search Hugging Face',
  'models.scanFolder': 'Rescan folder',
  'models.modelCount_one': '{{count}} model',
  'models.modelCount_other': '{{count}} models',
  'models.modelCount_few': '{{count}} models',
  'models.modelCount_many': '{{count}} models',
  'models.newChat': 'New chat',
  'models.loaded': 'Loaded',
  'models.confirmDelete': 'Confirm delete?',
  'models.deleteFailed': 'Delete failed: {{error}}',
  'models.scanAdded': '+{{count}} added',
  'models.scanFailed': '{{count}} failed',
  'models.scanNoNew': 'No new models',
  'models.scanError': 'Error: {{message}}',
  'models.dropHint': 'Drop files or folders onto this area to add them',
  'models.dropHere': 'Drop .gguf files or folder here to add',
  'models.dropOrBrowse': 'Drop {{ext}} files here, or switch to {{tab}} tab to download a model.',
  'models.loadFailed': 'Failed to load models',
  'models.tabs.ariaLabel': 'Models sections',

  'settings.title': 'Settings',
  'settings.subtitle': 'Configure providers, tools, and MCP servers',
  'settings.llamacpp': 'llama.cpp',
  'settings.ollama': 'Ollama',
  'settings.tools': 'Tools',
  'settings.mcp': 'MCP',
  'settings.contextSize': 'Context size',
  'settings.gpuLayers': 'GPU layers',
  'settings.batchSize': 'Batch size',
  'settings.threads': 'Threads',
  'settings.extraArgs': 'Extra arguments',
  'settings.always': 'Always',
  'settings.ask': 'Ask',
  'settings.deny': 'Deny',
  'settings.tabs.ariaLabel': 'Provider settings',
  'settings.sidecar.intro':
    'These parameters are used when HeliusAI starts the local llama.cpp server. The server starts automatically when you send a message in a chat using a local model. Defaults are tuned for a modest laptop (8 GB RAM, integrated GPU or no GPU). Raise context size and batch size on a powerful machine.',
  'settings.sidecar.hint.contextSize':
    '128 to 1048576. 2048 is a safe default; raise to 4096+ on powerful machines.',
  'settings.sidecar.hint.gpuLayers':
    '-1 = offload all to GPU, 0 = CPU only, N = first N layers on GPU. Default 0 is safe for any machine.',
  'settings.sidecar.hint.batchSize':
    '32 to 8192. Lower values reduce RAM/VRAM; 256 is safe for 8 GB machines.',
  'settings.sidecar.hint.threads': '0 = auto-detect. 4 is a safe manual value for laptops.',
  'settings.sidecar.hint.extraArgs':
    "Space-separated, e.g. --no-mmap. Leave empty unless you know what you're doing.",
  'settings.sidecar.placeholder.extraArgs': '--no-mmap',
  'settings.sidecar.reset': 'Reset to defaults',
  'settings.sidecar.saved': 'Saved',
  'settings.errors.minContext': 'Must be at least 128',
  'settings.errors.maxContext': 'Must be at most 1048576',
  'settings.errors.minGpu': 'Must be at least -1',
  'settings.errors.maxGpu': 'Must be at most 999',
  'settings.errors.minBatch': 'Must be at least 32',
  'settings.errors.maxBatch': 'Must be at most 8192',
  'settings.errors.minThreads': 'Must be at least 0',
  'settings.errors.maxThreads': 'Must be at most 128',
  'settings.errors.integer': 'Must be a whole number',
  'settings.ollama.intro':
    'Configure how HeliusAI talks to Ollama. The base URL must point at a running ollama serve instance.',
  'settings.ollama.baseUrl': 'Base URL',
  'settings.ollama.requestTimeout': 'Request timeout (seconds)',
  'settings.ollama.thinkMode': 'Think mode',
  'settings.ollama.thinkModeAuto': 'Auto (model decides)',
  'settings.ollama.thinkModeOn': 'On (always request thinking)',
  'settings.ollama.thinkModeOff': 'Off (never request thinking)',
  'settings.ollama.thinkModeHint': 'Requires Ollama 0.3.0+ for "on" mode.',
  'settings.ollama.errors.invalidUrl': 'Invalid URL',
  'settings.ollama.errors.badProtocol': 'Must be http:// or https://',
  'settings.ollama.errors.minTimeout': 'Must be at least 5 seconds',
  'settings.ollama.errors.maxTimeout': 'Must be at most 3600 seconds (1 hour)',
  'settings.mcp.intro':
    "Model Context Protocol — connect external tool servers. Each server's tools become available to the chat; calls prompt for approval before execution.",
  'settings.mcp.empty': 'No MCP servers yet. Click + Add server to connect one.',
  'settings.mcp.enabled': 'Enabled',
  'settings.mcp.addServer': 'Add server',
  'settings.mcp.reconnect': 'Reconnect',
  'settings.mcp.remove': 'Remove',
  'settings.mcp.status.connected': 'Connected',
  'settings.mcp.status.connecting': 'Connecting…',
  'settings.mcp.status.idle': 'Idle',
  'settings.mcp.status.failed': 'Failed',
  'settings.mcp.status.disabled': 'Disabled',
  'settings.mcp.status.connectedWithTools': 'Connected ({{count}} tools)',
  'settings.mcp.status.failedWithMessage': 'Failed: {{message}}',
  'settings.mcp.addForm.name': 'Name',
  'settings.mcp.addForm.namePlaceholder': 'e.g. github',
  'settings.mcp.addForm.nameRequired': 'Name is required',
  'settings.mcp.addForm.transport': 'Transport',
  'settings.mcp.addForm.transportStdio': 'stdio (subprocess)',
  'settings.mcp.addForm.transportSse': 'SSE (HTTP)',
  'settings.mcp.addForm.command': 'Command',
  'settings.mcp.addForm.commandPlaceholder': 'npx',
  'settings.mcp.addForm.args': 'Arguments (space-separated)',
  'settings.mcp.addForm.argsPlaceholder': '-y @modelcontextprotocol/server-filesystem /tmp',
  'settings.mcp.addForm.sseUrl': 'SSE URL',
  'settings.mcp.addForm.sseUrlPlaceholder': 'https://example.com/mcp/sse',
  'settings.mcp.addForm.sseUrlBadProtocol': 'SSE URL must start with http:// or https://',
  'settings.mcp.addForm.adding': 'Adding…',
  'settings.mcp.addForm.add': 'Add',
  'settings.mcp.addForm.cancel': 'Cancel',
  'settings.mcp.presets.title': 'Quick presets',
  'settings.mcp.presets.orManual': '— or configure manually —',
  'settings.mcp.preset.filesystem.name': 'Filesystem',
  'settings.mcp.preset.filesystem.desc': 'Read/write files and list directories in a sandbox',
  'settings.mcp.preset.fetch.name': 'Fetch',
  'settings.mcp.preset.fetch.desc': 'Fetch web pages and convert to markdown',
  'settings.mcp.preset.github.name': 'GitHub',
  'settings.mcp.preset.github.desc': 'GitHub API integration (issues, PRs, repos)',
  'settings.mcp.preset.braveSearch.name': 'Brave Search',
  'settings.mcp.preset.braveSearch.desc': 'Web search via Brave API (requires API key)',
  'settings.mcp.preset.typeuiShDocs.name': 'TypeUI Sh docs',
  'settings.mcp.preset.typeuiShDocs.desc': 'shfmt/shellcheck documentation via mcpservers.org',
  'settings.mcp.preset.custom.name': 'Custom',
  'settings.mcp.preset.custom.desc': 'Configure your own MCP server',
  'settings.tools.intro':
    'Built-in tools extend the chat model with file system access. By default each tool requires approval; choose Always to skip the dialog, or Deny to forbid. Changes apply to the next tool call.',
  'settings.tools.resetAll': 'Reset all to defaults',

  'err.modelNotFound': 'Model not found',
  'err.sidecarFailed': 'Sidecar failed',
  'err.permissionDenied': 'Permission denied',
  'err.networkError': 'Network error',
  'err.unknown': 'Unknown error',

  'export.markdown.label': 'Markdown',
  'export.markdown.description': 'Human-readable, thinking collapsed',
  'export.json.label': 'JSON',
  'export.json.description': 'Machine-readable, full data',

  'preset.placeholder': 'System prompt',
  'preset.ariaLabel': 'System prompt preset',
  'preset.default.label': 'Default',
  'preset.coder.label': 'Coder',
  'preset.translator.label': 'Translator',
  'preset.analyzer.label': 'Analyzer',
  'preset.default.description': 'Helpful general assistant',
  'preset.coder.description': 'Concise code expert',
  'preset.translator.description': 'Faithful translation',
  'preset.analyzer.description': 'Structured quantitative reasoning',
  'preset.custom': 'Custom prompt',
  'preset.custom.description': 'Write your own instructions',
  'preset.toast.applied': 'Applied preset',
  'preset.toast.noChat': 'Create a chat first',
  'preset.edit.title': 'Edit system prompt',
  'preset.edit.placeholder': 'You are a helpful AI assistant…',
  'preset.edit.hint': 'Applied to the current chat only. Switch back to a preset to overwrite.',
  'preset.edit.saved': 'Prompt updated',
  'preset.menu.change': 'Apply preset',
  'preset.menu.current': 'Current',
  'preset.manage.title': 'System prompt presets',
  'preset.manage.add': 'New preset',
  'preset.manage.addTitle': 'New preset',
  'preset.manage.editTitle': 'Edit preset',
  'preset.manage.empty': 'No custom presets yet',
  'preset.manage.deleteConfirm': 'Delete preset "{{name}}"?',
  'preset.manage.name': 'Name',
  'preset.manage.body': 'Prompt body',
  'preset.manage.description': 'Short description',
  'preset.manage.builtIn': 'Built-in',
  'preset.manage.custom': 'Custom',
  'preset.manage.requiredFields': 'Name and body are required.',

  'onboarding.welcome.title': 'Welcome to HeliusAI',
  'onboarding.welcome.body':
    'A local-first AI workspace. Your conversations stay on your machine, sidecars run models locally, and you decide which tools the model may call.',
  'onboarding.chat.title': 'Chats and sessions',
  'onboarding.chat.body':
    'Start a new chat from the sidebar. Each session remembers its model, system prompt, and history. Pin important conversations so they stay on top.',
  'onboarding.tools.title': 'Tools and MCP servers',
  'onboarding.tools.body':
    'HeliusAI can call local tools and MCP servers. You approve each call the first time, and can revoke access at any moment in Settings.',
  'onboarding.done.title': 'You are ready',
  'onboarding.done.body':
    'That is the basics. Configure a provider in Settings, then head back here and start a conversation. You can replay this tour from Settings.',

  'prompt.default': 'You are a helpful AI assistant.',
  'prompt.coder':
    'You are an expert software engineer. Always write clean, well-tested code with minimal comments. Prefer modern idioms. When explaining, give concrete code examples.',
  'prompt.translator':
    'You are a professional translator. Translate everything the user says into the target language while preserving tone, nuance, and formatting. Ask for clarification on ambiguous terms.',
  'prompt.analyzer':
    'You are a precise data analyst. Be quantitative, cite sources, and structure your output as tables, lists, or JSON when appropriate. Surface uncertainty explicitly.',
};

const RU: Dict = {
  'common.save': 'Сохранить',
  'common.cancel': 'Отмена',
  'common.close': 'Закрыть',
  'common.search': 'Поиск',
  'common.skip': 'Пропустить',
  'common.back': 'Назад',
  'common.next': 'Далее',
  'common.done': 'Готово',
  'common.error': 'Ошибка',
  'common.thinking': 'Думаю',
  'common.models': 'Модели',
  'common.settings': 'Настройки',
  'common.dragFiles': 'Перетащите файлы',
  'common.chat': 'Чат',
  'common.archived': 'Архив',
  'common.pinned': 'Закреплённые',
  'common.recent': 'Недавние',
  'common.askModel': 'Спросить модель',
  'common.stop': 'Остановить',
  'common.more': 'Ещё',
  'common.edit': 'Изменить',
  'common.copy': 'Копировать',
  'common.copied': 'Скопировано',
  'common.exported': 'Экспортировано',
  'common.exportFailed': 'Ошибка экспорта',
  'common.delete': 'Удалить',
  'common.load': 'Загрузить',
  'common.session': 'Сессия',
  'common.unnamedSession': 'Без названия',
  'common.unreachable': 'Недоступен',
  'common.offline': 'не в сети',
  'common.starting': 'Запуск…',
  'common.modelIsThinking': 'Модель думает…',
  'common.loading': 'Загрузка…',
  'time.now': 'сейчас',
  'time.minutes_one': '{{count}} мин',
  'time.minutes_few': '{{count}} мин',
  'time.minutes_many': '{{count}} мин',
  'time.minutes_other': '{{count}} мин',
  'time.hours_one': '{{count}} ч',
  'time.hours_few': '{{count}} ч',
  'time.hours_many': '{{count}} ч',
  'time.hours_other': '{{count}} ч',
  'time.days_one': '{{count}} дн',
  'time.days_few': '{{count}} дн',
  'time.days_many': '{{count}} дн',
  'time.days_other': '{{count}} дн',
  'session.rename': 'Переименовать',
  'session.pin': 'Закрепить',
  'session.unpin': 'Открепить',
  'session.archive': 'В архив',
  'session.unarchive': 'Из архива',
  'session.copyId': 'Копировать ID',
  'session.delete': 'Удалить',
  'session.actions': 'Действия с сессией',

  'chat.metricsTps': '{{value}} ток/с',
  'chat.metricsSeconds': '{{value}}с',
  'chat.metricsTokens': '{{value}} токенов',
  'chat.metricsPrompt': '{{value}} промпт',
  'chat.metricsTpsUnit': 'ток/с',
  'chat.metricsSecondsUnit': 'с',
  'chat.metricsTokensUnit': 'токенов',
  'chat.metricsPromptUnit': 'промпт',
  'chat.usedTools_one': 'Использовано {{count}} инструмент',
  'chat.usedTools_few': 'Использовано {{count}} инструментов',
  'chat.usedTools_many': 'Использовано {{count}} инструментов',
  'chat.usedTools_other': 'Использовано {{count}} инструментов',
  'chat.welcome': 'Отправьте сообщение, чтобы начать разговор',
  'chat.empty': 'Выберите чат из боковой панели',
  'chat.emptyAction': 'Выберите чат из боковой панели или нажмите + Новый чат, чтобы начать.',
  'chat.error': 'Ошибка чата',
  'chat.placeholder': 'Введите сообщение…',
  'chat.regenerate': 'Заново',
  'chat.stop': 'Остановить генерацию',
  'chat.copyMessage': 'Скопировать сообщение',
  'chat.regenerateResponse': 'Перегенерировать ответ',
  'chat.copyLast': 'Скопировать последнее сообщение',
  'chat.input.placeholder': 'Введите сообщение… (Enter — отправить, Shift+Enter — новая строка)',
  'chat.input.send': 'Отправить',
  'chat.input.sendTitle': 'Отправить сообщение',
  'chat.input.stopTitle': 'Остановить генерацию',
  'chat.input.attach': 'Прикрепить файлы',
  'chat.input.hintEnter': '— отправить',
  'chat.input.hintShift': '— новая строка',

  'sidecar.readyOnPort': 'Модель загружена на порту {{value}}',
  'sidecar.idle': 'Простой',
  'sidecar.ready': 'Готов',
  'sidecar.starting': 'Загрузка',
  'sidecar.error': 'Ошибка',
  'sidecar.failed': 'Sidecar не запустился',
  'sidecar.loading': 'Загрузка…',
  'sidecar.startModel': 'Загрузка модели…',
  'sidecar.ollamaUnreachable': 'Ollama недоступен',
  'sidecar.ollamaDown': 'Ollama недоступен — запустите ollama serve',
  'sidecar.ollamaOffline': 'Ollama не запущен',

  'tt.search': 'Поиск',
  'tt.hideSidebar': 'Скрыть панель',
  'tt.showSidebar': 'Показать панель',
  'tt.theme': 'Тема',
  'tt.model': 'Модель',
  'tt.provider': 'Провайдер',
  'tt.language': 'Язык',
  'tt.export': 'Экспорт',

  'theme.light': 'Светлая',
  'theme.dark': 'Тёмная',
  'theme.system': 'Системная',

  'models.title': 'Модели',
  'models.subtitle': 'Управляйте загруженными моделями и каталогом Hugging Face',
  'models.library': 'Библиотека',
  'models.browse': 'Обзор',
  'models.download': 'Скачать',
  'models.delete': 'Удалить',
  'models.quantization': 'Квантизация',
  'models.size': 'Размер',
  'models.noModels': 'Нет моделей',
  'models.scan': 'Пересканировать',
  'models.scanDir': 'Сканировать папку',
  'models.scanning': 'Сканирование…',
  'models.dropFiles': 'Перетащите файлы для прикрепления',
  'models.browseHF': 'Обзор Hugging Face',
  'models.searchHF': 'Поиск в Hugging Face',
  'models.scanFolder': 'Пересканировать папку',
  'models.modelCount_one': '{{count}} модель',
  'models.modelCount_few': '{{count}} модели',
  'models.modelCount_many': '{{count}} моделей',
  'models.modelCount_other': '{{count}} моделей',
  'models.newChat': 'Новый чат',
  'models.loaded': 'Загружено',
  'models.confirmDelete': 'Подтвердите удаление?',
  'models.deleteFailed': 'Не удалось удалить: {{error}}',
  'models.scanAdded': '+{{count}} добавлено',
  'models.scanFailed': '{{count}} ошибок',
  'models.scanNoNew': 'Новых моделей нет',
  'models.scanError': 'Ошибка: {{message}}',
  'models.dropHint': 'Перетащите файлы или папки в эту область, чтобы добавить',
  'models.dropHere': 'Перетащите .gguf файлы или папку сюда',
  'models.dropOrBrowse':
    'Перетащите {{ext}} файлы сюда или перейдите во вкладку {{tab}}, чтобы скачать модель.',
  'models.loadFailed': 'Не удалось загрузить модели',
  'models.tabs.ariaLabel': 'Разделы моделей',

  'settings.title': 'Настройки',
  'settings.subtitle': 'Настройте провайдеров, инструменты и MCP-серверы',
  'settings.llamacpp': 'llama.cpp',
  'settings.ollama': 'Ollama',
  'settings.tools': 'Инструменты',
  'settings.mcp': 'MCP',
  'settings.contextSize': 'Размер контекста',
  'settings.gpuLayers': 'GPU слои',
  'settings.batchSize': 'Размер батча',
  'settings.threads': 'Потоки',
  'settings.extraArgs': 'Доп. аргументы',
  'settings.always': 'Всегда',
  'settings.ask': 'Спрашивать',
  'settings.deny': 'Запретить',
  'settings.tabs.ariaLabel': 'Настройки провайдеров',
  'settings.sidecar.intro':
    'Эти параметры используются, когда HeliusAI запускает локальный llama.cpp сервер. Сервер стартует автоматически при отправке сообщения в чате с локальной моделью. Значения по умолчанию рассчитаны на ноутбук (8 ГБ RAM, интегрированная GPU или без неё). Увеличьте размер контекста и батча на мощной машине.',
  'settings.sidecar.hint.contextSize':
    'от 128 до 1048576. 2048 — безопасное значение по умолчанию; увеличьте до 4096+ на мощных машинах.',
  'settings.sidecar.hint.gpuLayers':
    '-1 = всё на GPU, 0 = только CPU, N = первые N слоёв на GPU. 0 безопасен для любой машины.',
  'settings.sidecar.hint.batchSize':
    'от 32 до 8192. Меньшие значения экономят RAM/VRAM; 256 безопасно для 8 ГБ.',
  'settings.sidecar.hint.threads':
    '0 = автоопределение. 4 — безопасное ручное значение для ноутбуков.',
  'settings.sidecar.hint.extraArgs':
    'Через пробел, например --no-mmap. Оставьте пустым, если не уверены.',
  'settings.sidecar.placeholder.extraArgs': '--no-mmap',
  'settings.sidecar.reset': 'Сбросить к значениям по умолчанию',
  'settings.sidecar.saved': 'Сохранено',
  'settings.errors.minContext': 'Минимум 128',
  'settings.errors.maxContext': 'Максимум 1048576',
  'settings.errors.minGpu': 'Минимум -1',
  'settings.errors.maxGpu': 'Максимум 999',
  'settings.errors.minBatch': 'Минимум 32',
  'settings.errors.maxBatch': 'Максимум 8192',
  'settings.errors.minThreads': 'Минимум 0',
  'settings.errors.maxThreads': 'Максимум 128',
  'settings.errors.integer': 'Должно быть целым числом',
  'settings.ollama.intro':
    'Настройте, как HeliusAI общается с Ollama. Base URL должен указывать на запущенный экземпляр ollama serve.',
  'settings.ollama.baseUrl': 'Base URL',
  'settings.ollama.requestTimeout': 'Таймаут запроса (сек)',
  'settings.ollama.thinkMode': 'Режим размышлений',
  'settings.ollama.thinkModeAuto': 'Авто (модель решает)',
  'settings.ollama.thinkModeOn': 'Вкл (всегда запрашивать размышления)',
  'settings.ollama.thinkModeOff': 'Выкл (никогда не запрашивать)',
  'settings.ollama.thinkModeHint': 'Требует Ollama 0.3.0+ для режима «Вкл».',
  'settings.ollama.errors.invalidUrl': 'Некорректный URL',
  'settings.ollama.errors.badProtocol': 'Должен быть http:// или https://',
  'settings.ollama.errors.minTimeout': 'Минимум 5 секунд',
  'settings.ollama.errors.maxTimeout': 'Максимум 3600 секунд (1 час)',
  'settings.mcp.intro':
    'Model Context Protocol — подключайте внешние серверы инструментов. Инструменты каждого сервера становятся доступны чату; вызовы запрашивают подтверждение перед выполнением.',
  'settings.mcp.empty': 'Пока нет MCP-серверов. Нажмите + Добавить сервер, чтобы подключить.',
  'settings.mcp.enabled': 'Включён',
  'settings.mcp.addServer': 'Добавить сервер',
  'settings.mcp.reconnect': 'Переподключить',
  'settings.mcp.remove': 'Удалить',
  'settings.mcp.status.connected': 'Подключён',
  'settings.mcp.status.connecting': 'Подключение…',
  'settings.mcp.status.idle': 'Простой',
  'settings.mcp.status.failed': 'Ошибка',
  'settings.mcp.status.disabled': 'Отключён',
  'settings.mcp.status.connectedWithTools': 'Подключён ({{count}} инструментов)',
  'settings.mcp.status.failedWithMessage': 'Ошибка: {{message}}',
  'settings.mcp.addForm.name': 'Название',
  'settings.mcp.addForm.namePlaceholder': 'напр. github',
  'settings.mcp.addForm.nameRequired': 'Название обязательно',
  'settings.mcp.addForm.transport': 'Транспорт',
  'settings.mcp.addForm.transportStdio': 'stdio (подпроцесс)',
  'settings.mcp.addForm.transportSse': 'SSE (HTTP)',
  'settings.mcp.addForm.command': 'Команда',
  'settings.mcp.addForm.commandPlaceholder': 'npx',
  'settings.mcp.addForm.args': 'Аргументы (через пробел)',
  'settings.mcp.addForm.argsPlaceholder': '-y @modelcontextprotocol/server-filesystem /tmp',
  'settings.mcp.addForm.sseUrl': 'SSE URL',
  'settings.mcp.addForm.sseUrlPlaceholder': 'https://example.com/mcp/sse',
  'settings.mcp.addForm.sseUrlBadProtocol': 'SSE URL должен начинаться с http:// или https://',
  'settings.mcp.addForm.adding': 'Добавление…',
  'settings.mcp.addForm.add': 'Добавить',
  'settings.mcp.addForm.cancel': 'Отмена',
  'settings.mcp.presets.title': 'Быстрые пресеты',
  'settings.mcp.presets.orManual': '— или настройте вручную —',
  'settings.mcp.preset.filesystem.name': 'Файловая система',
  'settings.mcp.preset.filesystem.desc': 'Чтение/запись файлов и список директорий в песочнице',
  'settings.mcp.preset.fetch.name': 'Fetch',
  'settings.mcp.preset.fetch.desc': 'Загрузка веб-страниц и конвертация в markdown',
  'settings.mcp.preset.github.name': 'GitHub',
  'settings.mcp.preset.github.desc': 'Интеграция с GitHub API (issues, PRs, репозитории)',
  'settings.mcp.preset.braveSearch.name': 'Brave Search',
  'settings.mcp.preset.braveSearch.desc': 'Веб-поиск через Brave API (нужен API ключ)',
  'settings.mcp.preset.typeuiShDocs.name': 'TypeUI Sh docs',
  'settings.mcp.preset.typeuiShDocs.desc': 'Документация shfmt/shellcheck через mcpservers.org',
  'settings.mcp.preset.custom.name': 'Свой',
  'settings.mcp.preset.custom.desc': 'Настройте свой MCP-сервер',
  'settings.tools.intro':
    'Встроенные инструменты расширяют модель файловой системой. По умолчанию каждый вызов требует подтверждения; выберите «Всегда», чтобы пропускать диалог, или «Запретить», чтобы заблокировать. Изменения применяются к следующему вызову.',
  'settings.tools.resetAll': 'Сбросить все к значениям по умолчанию',

  'err.modelNotFound': 'Модель не найдена',
  'err.sidecarFailed': 'Sidecar не запустился',
  'err.permissionDenied': 'Доступ запрещён',
  'err.networkError': 'Ошибка сети',
  'err.unknown': 'Неизвестная ошибка',

  'export.markdown.label': 'Markdown',
  'export.markdown.description': 'Читаемый, думалка свёрнута',
  'export.json.label': 'JSON',
  'export.json.description': 'Машиночитаемый, полные данные',

  'preset.placeholder': 'Системный промпт',
  'preset.ariaLabel': 'Пресет системного промпта',
  'preset.default.label': 'По умолчанию',
  'preset.coder.label': 'Кодер',
  'preset.translator.label': 'Переводчик',
  'preset.analyzer.label': 'Аналитик',
  'preset.default.description': 'Полезный ассистент общего назначения',
  'preset.coder.description': 'Лаконичный эксперт по коду',
  'preset.translator.description': 'Точный перевод с сохранением стиля',
  'preset.analyzer.description': 'Структурированный количественный анализ',
  'preset.custom': 'Свой промпт',
  'preset.custom.description': 'Написать инструкции вручную',
  'preset.toast.applied': 'Пресет применён',
  'preset.toast.noChat': 'Сначала создайте чат',
  'preset.edit.title': 'Изменить системный промпт',
  'preset.edit.placeholder': 'Вы полезный AI-ассистент…',
  'preset.edit.hint':
    'Применяется только к текущему чату. Вернитесь к пресету, чтобы перезаписать.',
  'preset.edit.saved': 'Промпт обновлён',
  'preset.menu.change': 'Применить пресет',
  'preset.menu.current': 'Текущий',
  'preset.manage.title': 'Пресеты системного промпта',
  'preset.manage.add': 'Новый пресет',
  'preset.manage.addTitle': 'Новый пресет',
  'preset.manage.editTitle': 'Изменить пресет',
  'preset.manage.empty': 'Пользовательских пресетов нет',
  'preset.manage.deleteConfirm': 'Удалить пресет «{{name}}»?',
  'preset.manage.name': 'Название',
  'preset.manage.body': 'Текст промпта',
  'preset.manage.description': 'Краткое описание',
  'preset.manage.builtIn': 'Встроенные',
  'preset.manage.custom': 'Пользовательские',
  'preset.manage.requiredFields': 'Заполните название и текст промпта.',

  'onboarding.welcome.title': 'Добро пожаловать в HeliusAI',
  'onboarding.welcome.body':
    'Локальный AI-воркспейс. Ваши разговоры остаются на машине, модели запускаются локально, и вы решаете, какие инструменты модель может вызывать.',
  'onboarding.chat.title': 'Чаты и сессии',
  'onboarding.chat.body':
    'Начните новый чат из боковой панели. Каждая сессия запоминает свою модель, системный промпт и историю. Закрепляйте важные разговоры наверху.',
  'onboarding.tools.title': 'Инструменты и MCP-серверы',
  'onboarding.tools.body':
    'HeliusAI может вызывать локальные инструменты и MCP-серверы. Вы одобряете каждый вызов при первом использовании и можете отозвать доступ в любой момент в Настройках.',
  'onboarding.done.title': 'Готово',
  'onboarding.done.body':
    'Это основы. Настройте провайдера в Настройках, затем вернитесь сюда и начните разговор. Этот тур можно повторить из Настроек.',

  'prompt.default': 'Вы полезный AI-ассистент.',
  'prompt.coder':
    'Вы — эксперт-разработчик. Пишите чистый, хорошо покрытый тестами код с минимальными комментариями. Предпочитайте современные идиомы. При объяснении давайте конкретные примеры кода.',
  'prompt.translator':
    'Вы профессиональный переводчик. Переводите всё, что говорит пользователь, сохраняя тон, нюансы и форматирование. Спрашивайте уточнения при неоднозначности.',
  'prompt.analyzer':
    'Вы точный data-аналитик. Будьте количественны, цитируйте источники, структурируйте вывод в таблицы/списки/JSON. Явно отмечайте неопределённость.',
};

const PLURAL_RULES: Record<Locale, (n: number) => 'one' | 'few' | 'many' | 'other'> = {
  en: (n) => (n === 1 ? 'one' : 'other'),
  ru: (n) => {
    const mod10 = n % 10;
    const mod100 = n % 100;
    if (mod10 === 1 && mod100 !== 11) return 'one';
    if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return 'few';
    return 'many';
  },
};

function interpolate(template: string, vars?: Vars): string {
  if (!vars) return template;
  return template.replace(/\{\{(\w+)\}\}/g, (m, name: string) => {
    if (Object.prototype.hasOwnProperty.call(vars, name)) {
      return String(vars[name]);
    }
    return m;
  });
}

function resolvePluralKey(base: string, locale: Locale, n: number): string {
  const rule = PLURAL_RULES[locale] ?? PLURAL_RULES.en;
  const cat = rule(n);
  return `${base}_${cat}`;
}

function translateRaw(key: TranslationKey, locale: Locale, vars?: Vars, fallback?: string): string {
  const dict = locale === 'ru' ? RU : EN;
  let template: string | undefined = dict[key];
  if (template === undefined && vars && typeof (vars as Vars).count === 'number') {
    template = dict[resolvePluralKey(key, locale, (vars as Vars).count as number)];
  }
  if (template === undefined) {
    template = EN[key];
  }
  if (template === undefined) {
    return fallback ?? key;
  }
  // Sanity check: if the template still has unsubstituted `{{...}}`
  // placeholders, the caller probably forgot to pass a `vars` object
  // (or a `count` for plural keys). Surface a console warning so
  // the bug is loud during development instead of leaking
  // `{{count}}` into the UI.
  const result = interpolate(template, vars);
  if (/\{\{\w+\}\}/.test(result)) {
    console.warn(
      `[i18n] unsubstituted placeholder in "${key}": got ${JSON.stringify(result)}. ` +
        `Did you forget to pass vars? (template=${JSON.stringify(template)}, vars=${JSON.stringify(vars)})`,
    );
  }
  return result;
}

export function t(
  key: TranslationKey,
  varsOrFallback?: Vars | string,
  maybeFallback?: string,
): string {
  const locale = useLocale.getState().locale;
  let vars: Vars | undefined;
  let fallback: string | undefined;
  if (typeof varsOrFallback === 'string') {
    fallback = varsOrFallback;
  } else {
    vars = varsOrFallback;
    fallback = maybeFallback;
  }
  return translateRaw(key, locale, vars, fallback);
}

export function useT(): (
  key: TranslationKey,
  varsOrFallback?: Vars | string,
  maybeFallback?: string,
) => string {
  const locale = useLocale((s) => s.locale);
  return useCallback(
    (key, varsOrFallback, maybeFallback) => {
      let vars: Vars | undefined;
      let fallback: string | undefined;
      if (typeof varsOrFallback === 'string') {
        fallback = varsOrFallback;
      } else {
        vars = varsOrFallback;
        fallback = maybeFallback;
      }
      return translateRaw(key, locale, vars, fallback);
    },
    [locale],
  );
}
