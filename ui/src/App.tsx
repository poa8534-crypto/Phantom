import { checkProgress } from './checkProgress';
import { nextBusyId } from './busyChat';
import { CloudUpload } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from './api';
import { ChatCommandPane } from './components/ChatCommandPane';
import { ExecutionStudio } from './components/ExecutionStudio';
import type { OpenRequest } from './components/studio/BrowserPane';
import { paneForKey } from './components/studio/panes';
import { SecurityGuard } from './components/SecurityGuard';
import { firstToday, launchGreeting, partOfDay } from './greeting';
import { Sidebar } from './components/Sidebar';
import { SettingsModal } from './components/modals/SettingsModal';
import { ControlModal } from './components/modals/ControlModal';
import { Subtitles } from './components/Subtitles';
import { Outputs, REPORTS_CHANGED } from './components/Outputs';
import { AgentsMap, nodesOf } from './components/AgentsMap';
import { UtilBar, UTIL_WIDTH } from './components/UtilBar';
import { FlagsFound, RightNow, ThisChallenge } from './components/BarSections';
import { activityLabel, lastLine as newestLine, waitingFor, type Waiting } from './components/barStatus';
import { TitleBar } from './components/TitleBar';
import { VoiceStage, type StageTask } from './components/VoiceStage';
import { useVoice } from './voice/useVoice';
import { isWebSearch, webQuestion } from './voice/speakable';
import { waitForTurn } from './voice/asking';
import { useOverlay } from './voice/overlay';
import type { VoiceOrbState } from './orb/VoiceOrb';
import { ResizeHandle, usePersistentFlag, usePersistentNumber } from './layout';
import { BackendStatusModal } from './components/modals/BackendStatusModal';
import { ChallengeModal } from './components/modals/ChallengeModal';
import { ScreenCaptureModal } from './components/modals/ScreenCaptureModal';
import type {
  AgentModelId,
  Challenge,
  ChallengeCategory,
  StudioTab,
  ThemeMode,
  WorkspaceState,
} from './types';
import { MODELS } from './types';

/** Only the dev harness passes this, to show the voice stage without a microphone. */
export interface DemoVoice {
  on: boolean;
  state?: VoiceOrbState;
  caption?: string;
  transcript?: string;
  tasks?: StageTask[];
}

export default function App({ demoVoice }: { demoVoice?: DemoVoice } = {}) {
  const [workspace, setWorkspace] = useState<WorkspaceState | null>(null);
  const [light, setLight] = usePersistentFlag('ctfdeck.light', false);
  const theme: ThemeMode = light ? 'light' : 'dark';
  const [modelId, setModelId] = useState<AgentModelId>(() => {
    try {
      const saved = localStorage.getItem('ctfdeck.model');
      return MODELS.find((m) => m.id === saved)?.id ?? 'claude';
    } catch {
      return 'claude';
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem('ctfdeck.model', modelId);
    } catch {
      /* storage unavailable */
    }
  }, [modelId]);
  const [activeTab, setActiveTab] = useState<StudioTab>('investigate');
  // The first screen is a clean home; it becomes the conversation view after the first question.
  const [home, setHome] = useState(true);
  const [orbInfo, setOrbInfo] = useState<{ state: VoiceOrbState; caption?: string }>({ state: 'idle' });
  const stageLevel = useRef(0);
  // Panels: widths are remembered; narrow windows start with the tools panel closed.
  const [sidebarOpen, setSidebarOpen] = usePersistentFlag('ctfdeck.sidebar', true);
  const [studioOpen, setStudioOpen] = usePersistentFlag('ctfdeck.studio', window.innerWidth >= 1150);
  const [sidebarWidth, setSidebarWidth] = usePersistentNumber('ctfdeck.sidebarWidth', 264, 200, 400);
  const [studioWidth, setStudioWidth] = usePersistentNumber('ctfdeck.studioWidth', 580, 320, 1400);
  const [barOpen, setBarOpen] = usePersistentFlag('ctfdeck.bar', true);
  const [studioMax, setStudioMax] = useState(false);
  const [browserRequest, setBrowserRequest] = useState<OpenRequest | null>(null);
  // Panel limits follow the window.
  const [windowWidth, setWindowWidth] = useState(window.innerWidth);
  useEffect(() => {
    const resized = () => setWindowWidth(window.innerWidth);
    window.addEventListener('resize', resized);
    return () => window.removeEventListener('resize', resized);
  }, []);

  const [isBusy, setIsBusy] = useState(false);
  const [isFetchingUrl, setIsFetchingUrl] = useState(false);
  const [resolvingApprovalId, setResolvingApprovalId] = useState<string | null>(null);
  // Newest output of the tool that is running now.
  const [live, setLive] = useState('');
  const [running, setRunning] = useState(false);
  // Whether what runs is a tool, or a longer step such as the agents thinking.
  const [runningTool, setRunningTool] = useState(false);
  const [connected, setConnected] = useState(false);

  const [dragActive, setDragActive] = useState(false);

  const [showCaptureModal, setShowCaptureModal] = useState(false);
  const [challengeModalState, setChallengeModalState] = useState<{
    open: boolean;
    editMode: boolean;
  }>({ open: false, editMode: false });
  const [showBackendModal, setShowBackendModal] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showControl, setShowControl] = useState(false);
  const closeControl = useCallback(() => setShowControl(false), []);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [failure, setFailure] = useState('');
  const [pendingPrompt, setPendingPrompt] = useState('');

  const showToast = useCallback((msg: string) => {
    setToastMsg(msg);
    // Errors stay long enough to be read.
    setTimeout(() => {
      setToastMsg((cur) => (cur === msg ? null : cur));
    }, msg.length > 40 ? 8000 : 2600);
  }, []);

  // Sync Tailwind v4 .dark class on <html>
  useEffect(() => {
    const root = document.documentElement;
    if (theme === 'dark') {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
  }, [theme]);

  // A promise nobody handled must become a message, not a silent failure.
  useEffect(() => {
    const onRejection = (e: PromiseRejectionEvent) => {
      e.preventDefault();
      showToast(String(e.reason?.message ?? e.reason ?? 'Something failed'));
    };
    window.addEventListener('unhandledrejection', onRejection);
    return () => window.removeEventListener('unhandledrejection', onRejection);
  }, [showToast]);

  // Which machine is doing the work: null means this one.
  const [host, setHost] = useState<string | null>(null);

  const lastLoadError = useRef('');

  /** Load the saved challenges, keeping the open one if it is still there. */
  const reload = useCallback(async () => {
    try {
      const data = await api.workspace();
      setWorkspace((prev) => {
        const keep = data.challenges.some((c) => c.id === prev?.activeChallengeId);
        return keep ? { ...data, activeChallengeId: prev!.activeChallengeId } : data;
      });
      setConnected(true);
      setFailure('');
      lastLoadError.current = '';
    } catch (e) {
      setConnected(false);
      setFailure(String(e));
      // The remote poll retries every 5 s: say it once, not each time.
      if (lastLoadError.current !== String(e)) showToast(String(e));
      lastLoadError.current = String(e);
    }
  }, [showToast]);

  useEffect(() => {
    reload();
    if (!host) return;
    // Pick up what was done on the host itself.
    const timer = setInterval(() => {
      if (!document.hidden && !busyRef.current) reload();
    }, 5000);
    return () => clearInterval(timer);
  }, [host, reload]);

  const activeChallenge: Challenge | undefined =
    workspace?.challenges.find((c) => c.id === workspace.activeChallengeId) ||
    workspace?.challenges[0];
  const busyRef = useRef(false);
  const activeId = useRef('');
  activeId.current = activeChallenge?.id ?? '';
  busyRef.current = isBusy || running || isFetchingUrl || resolvingApprovalId !== null;
  // The chat being worked on is marked in the left list, so you can tell which one is in use.
  const [busyChatId, setBusyChatId] = useState<string | null>(null);
  const activeIdNow = home ? '' : activeChallenge?.id ?? '';
  useEffect(() => {
    setBusyChatId((prev) => nextBusyId(prev, busyRef.current, activeIdNow));
  }, [isBusy, running, isFetchingUrl, resolvingApprovalId, activeIdNow]);

  const replaceChallengeInState = useCallback((updated: Challenge) => {
    setWorkspace((prev) => {
      if (!prev) return prev;
      const exists = prev.challenges.some((c) => c.id === updated.id);
      const nextChallenges = exists
        ? prev.challenges.map((c) => (c.id === updated.id ? updated : c))
        : [...prev.challenges, updated];
      return { ...prev, challenges: nextChallenges };
    });
  }, []);

  /** Run a backend action, show its result, and report failures. */
  const apply = useCallback(
    async (action: Promise<Challenge>, done?: string) => {
      try {
        replaceChallengeInState(await action);
        if (done) showToast(done);
        return true;
      } catch (e) {
        showToast(String(e));
        // A refusal can leave something to answer, such as a new address on the target card.
        reload();
        return false;
      }
    },
    [replaceChallengeInState, showToast, reload],
  );

  const addFileRef = useRef<(path: string) => Promise<void>>(async () => {});
  const addFile = useCallback((path: string) => addFileRef.current(path), []);

  useEffect(() => {
    const listeners = [
      api.onChallenge(replaceChallengeInState),
      api.onOutput((id, text) => {
        if (id === activeId.current) setLive((old) => (old + text).slice(-20000));
      }),
      api.onFileDrag(setDragActive, addFile),
    ];
    return () => {
      listeners.forEach((l) => l.then((stop) => stop()));
    };
  }, [replaceChallengeInState, addFile]);

  /** Picking a challenge in the sidebar opens its conversation. */
  const handleSelectChallenge = (id: string) => {
    setHome(false);
    setLive('');
    setPendingPrompt('');
    setWorkspace((prev) => (prev ? { ...prev, activeChallengeId: id } : prev));
  };

  /** Archive or delete a chat; the list is replaced by what the backend now holds. */
  const retire = async (id: string, kind: 'archive' | 'delete') => {
    try {
      const state = kind === 'archive' ? await api.archive(id) : await api.remove(id);
      const wasOpen = !home && activeChallenge?.id === id;
      setWorkspace((prev) => ({ ...state, activeChallengeId: prev?.activeChallengeId && state.challenges.some((c) => c.id === prev.activeChallengeId) ? prev.activeChallengeId : state.activeChallengeId }));
      if (wasOpen) setHome(true);
      showToast(kind === 'archive' ? 'Archived' : 'Deleted');
    } catch (e) {
      showToast(String(e));
    }
  };

  /** A short, readable title for a challenge quick-started from a question. */
  const titleFromPrompt = (prompt: string) => {
    const words = prompt.trim().split(/\s+/).slice(0, 8).join(' ');
    const title = words.length > 60 ? `${words.slice(0, 57)}...` : words;
    return title || `New challenge ${new Date().toLocaleTimeString()}`;
  };

  /** A real new challenge, numbered only if the name is taken. Returns its id, or null if it failed. */
  const startChallenge = async (title: string, statement: string) => {
    try {
      for (let n = 1; ; n++) {
        try {
          const { state, id } = await api.create(n === 1 ? title : `${title} (${n})`, 'misc', '', statement);
          setWorkspace({ ...state, activeChallengeId: id });
          return id;
        } catch (e) {
          if (!String(e).includes('already exists') || n > 20) throw e;
        }
      }
    } catch (e) {
      showToast(String(e));
      return null;
    }
  };

  addFileRef.current = async (path: string) => {
    let id: string | null = activeId.current;
    const fresh = home;
    if (fresh) id = await startChallenge(titleFromPrompt(path.split('/').pop() ?? 'File'), '');
    if (!id) return;
    if (fresh) setHome(false);
    if (await apply(api.addFile(id, path), 'File examined')) openStudioTab('investigate');
  };

  /** Returns false if it failed, so the question can be put back. */
  const handleSendCommand = async (prompt: string, imageBase64?: string, web = false, onStart?: (challengeId: string) => boolean, desktop = false) => {
    if (isBusy || running) return false;
    let targetId = home ? null : (activeChallenge?.id ?? null);
    if (home) {
      // A real new challenge, not whatever happened to be open last: give it
      // a name from the question, and fall back only on a name collision.
      targetId = await startChallenge(titleFromPrompt(prompt), prompt);
    }
    if (!targetId) return false;
    // Voice: the challenge it really goes to (a new one from the home screen), and the last word on sending it.
    if (onStart && !onStart(targetId)) return false;
    setHome(false);
    setIsBusy(true);
    setPendingPrompt(prompt);
    try {
      // `onStart` is only given by voice: its answer is written to be said aloud.
      return await apply(api.ask(targetId, modelId, web ? webQuestion(prompt) : prompt, imageBase64, web, !!onStart, desktop));
    } finally {
      // Whatever happens, the pane must not stay stuck on "Working".
      setPendingPrompt('');
      setIsBusy(false);
    }
  };

  const sendRef = useRef(handleSendCommand);
  sendRef.current = handleSendCommand;

  // Voice: the microphone and speaker live in a separate worker; this connects them to the conversation.
  const voiceWorking =
    running ||
    resolvingApprovalId !== null ||
    (activeChallenge?.squadWorkers.some((w) => w.status === 'running' || w.status === 'waiting_approval') ?? false);
  const voice = useVoice({
    // After an interruption the old reply may still be finishing: wait a moment for the turn to be free, so the
    // new question is not refused.
    onAsk: async (text, onStart, isCurrent) => {
      // "Search the web for ...": a web search, with only the question sent out. Typed text never does this.
      const web = isWebSearch(text);
      if (web && modelId !== 'claude') return 'Web search needs Claude. Choose Claude as the model, then ask again.';
      // Wait for the cancelled turn to finish (the turn machine gives up on a question that waits too long). A newer
      // question, or you cutting in, makes this one stale: it is then never sent.
      const free = await waitForTurn(() => busyRef.current, isCurrent);
      if (free === 'stale') return true;
      if (free === 'busy') return false;
      return sendRef.current(text, undefined, web, onStart); // the newest handler, not the one from the render that started waiting
    },
    // Only the reply being written is cancelled: a running command or agent is never touched, and the cut-off
    // reply is saved as what was said so far, not as an error.
    onCancelReply: () => {
      api.cancelReply().catch(() => {});
    },
    onNotice: showToast,
    challengeId: activeChallenge?.id ?? '',
    messages: activeChallenge?.messages ?? [],
    working: voiceWorking,
    level: stageLevel,
  });
  const voiceOn = voice.voiceOn || (demoVoice?.on ?? false);
  // While you talk with the assistant and this window is not in front, the orb floats at the bottom of the screen.
  // The opening: once per launch, after the chats have loaded. A switch in the sidebar turns it off.
  const [greetOn, setGreetOn] = usePersistentFlag('ctfdeck.greet', true);
  const greeted = useRef(false);
  const voiceGreet = voice.greet;
  const voiceStopRef = useRef(voice.stop);
  voiceStopRef.current = voice.stop;
  const lastName = workspace?.challenges.at(-1)?.name ?? '';
  useEffect(() => {
    if (!greetOn || greeted.current || !workspace || demoVoice) return;
    greeted.current = true;
    const first = firstToday();
    api
      .greet(partOfDay(new Date()), lastName, first)
      .then((r) => r.text)
      .catch(() => launchGreeting()) // offline or no Claude: the plain line
      .then((text) => voiceGreet(text));
  }, [greetOn, workspace, lastName, voiceGreet, demoVoice]);
  // When a check starts running, the site itself appears on the right, once per challenge.
  const shownSite = useRef('');
  // Rejecting a step, or changing a setting, is not a check starting: it must not pull the right panel to the site.
  const siteOnRun = useRef(true);
  const sawRunning = useRef(false);
  const scanning = running || resolvingApprovalId !== null;
  if (scanning) sawRunning.current = true;
  useEffect(() => {
    const c = workspace?.challenges.find((x) => x.id === workspace.activeChallengeId);
    if (!scanning || !siteOnRun.current || !c || !/^https?:\/\//i.test(c.targetUrl) || shownSite.current === c.id) return;
    shownSite.current = c.id;
    setBrowserRequest((old) => ({ url: c.targetUrl, n: (old?.n ?? 0) + 1 }));
    setActiveTab('browser');
    setStudioOpen(true);
  }, [scanning, workspace, setStudioOpen]);
  // When every step of a check has run: the analyst records what was found, and the orb says the main points.
  const summarised = useRef('');
  const steps0 = workspace?.challenges.find((x) => x.id === workspace.activeChallengeId)?.experiments ?? [];
  const pending0 = steps0.filter((e) => e.status === 'pending').length;
  const done0 = steps0.filter((e) => e.status === 'approved').length;
  const activeId0 = workspace?.activeChallengeId ?? '';
  useEffect(() => {
    const key = `${activeId0}:${done0}`;
    if (!activeId0 || pending0 > 0 || done0 < 2 || scanning || summarised.current === key) return;
    // Only after a stretch of steps ran in this launch: opening an old challenge says nothing.
    if (!sawRunning.current) return;
    summarised.current = key;
    sawRunning.current = false;
    (async () => {
      try {
        const r = await api.investigate(activeId0, 'analyst');
        // The report is designed by the model while this is said, and appears under Outputs when it is done.
        const asked = api
          .reportAi(activeId0, modelId)
          .catch(() => api.reportPdf(activeId0)) // offline, or no Claude: the standard report
          .then(() => {
            window.dispatchEvent(new Event(REPORTS_CHANGED));
            showToast('The PDF report is ready under Outputs');
          })
          .catch((e) => showToast(`The report could not be made: ${e}`));
        void asked;
        const found = r.challenge.findings.slice(-3).map((f) => f.text.replace(/\s+/g, ' ').slice(0, 140));
        const line = found.length
          ? `The check is finished. I recorded ${r.challenge.findings.length} finding${r.challenge.findings.length > 1 ? 's' : ''}. ${found[0]}. I am writing the PDF report now; it will show up under Outputs. Shall we go through them?`
          : 'The check is finished, and nothing solid came out of it. The record is in Plan.';
        replaceChallengeInState(r.challenge);
        setActiveTab('investigate');
        setStudioOpen(true);
        voiceGreet(line);
      } catch (e) {
        showToast(`The check finished, but the summary failed: ${e}`);
      }
    })();
  }, [activeId0, pending0, done0, scanning]);
  // Solved: the report with screenshots was made on its own. Say so, and show it under Outputs.
  useEffect(() => {
    const stop = api.onSolvedReport((_id, _name, flags) => {
      window.dispatchEvent(new Event(REPORTS_CHANGED));
      showToast(`Solved${flags[0] ? `: ${flags[0]}` : ''}. The report with screenshots is ready under Outputs.`);
    });
    return () => {
      stop.then((f) => f());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // The model asked to show a page, and the backend allowed it (the target, or an address you wrote). Once per reply.
  useEffect(() => {
    const stop = api.onOpenUrl((id, url) => {
      setBrowserRequest((old) => ({ url, n: (old?.n ?? 0) + 1 }));
      setActiveTab('browser');
      setStudioOpen(true);
      showToast(`Opened in the Browser: ${url}`);
      void id;
    });
    return () => {
      stop.then((f) => f());
    };
  }, [setStudioOpen]);
  // Esc pressed while the floating orb was showing (the Phantom window was behind another one): end the voice.
  useEffect(() => {
    let stop: (() => void) | undefined;
    import('@tauri-apps/api/event').then(({ listen }) => listen('overlay-esc', () => voiceStopRef.current())).then((f) => (stop = f)).catch(() => undefined);
    return () => stop?.();
  }, []);
  // Esc closes the microphone it opened.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && voice.voiceOn) voice.stop();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [voice]);

  useOverlay(voice.voiceOn, { state: voice.orbState, caption: voice.caption, heard: voice.heard || undefined, said: voice.said || undefined, mood: voice.mood });

  /** Anything that runs tools: show the terminal, live output and Stop. */
  const runTool = async (action: () => Promise<Challenge>, done: string, inline = false) => {
    setLive('');
    setRunning(true);
    setRunningTool(true);
    // A command approved in the chat shows its output in its own card.
    if (!inline) {
      setActiveTab('terminal');
      setStudioOpen(true);
    }
    try {
      const ok = await apply(action(), done);
      if (ok) setLive('');
      return ok;
    } finally {
      setRunning(false);
      setRunningTool(false);
    }
  };

  /** A long action whose result is a challenge, or nothing. */
  const work = async (action: () => Promise<unknown>, done: string) => {
    siteOnRun.current = !/^(Rejected|Mode changed|Severity saved|Saved)/.test(done);
    setRunning(true);
    setLive('');
    try {
      const result = (await action()) as Challenge | null;
      if (result?.id) replaceChallengeInState(result);
      showToast(done);
      return true;
    } catch (e) {
      showToast(String(e));
      // Show whatever was recorded before it failed.
      reload();
      return false;
    } finally {
      setRunning(false);
    }
  };

  const handleResolveApproval = async (
    approvalId: string,
    decision: 'approved' | 'rejected',
    confirm?: string,
    isolated?: boolean
  ) => {
    if (!activeChallenge) return;
    siteOnRun.current = decision === 'approved';
    setResolvingApprovalId(approvalId);
    const id = activeChallenge.id;
    try {
      if (decision === 'approved') {
        await runTool(() => api.decide(id, approvalId, true, confirm, isolated), 'Command finished', true);
      } else {
        await apply(api.decide(id, approvalId, false), 'Command rejected');
      }
    } finally {
      setResolvingApprovalId(null);
    }
  };

  const handleFetchUrl = async (url: string) => {
    if (!activeChallenge) return;
    setIsFetchingUrl(true);
    try {
      await apply(api.fetchUrl(activeChallenge.id, url), `Fetched ${url}`);
    } finally {
      setIsFetchingUrl(false);
    }
  };

  const handlePickFile = async () => {
    try {
      const path = await api.pickFile();
      if (path) await addFile(path);
    } catch (e) {
      showToast(String(e));
    }
  };

  const handleSaveChallengeForm = async (payload: {
    name: string;
    category: ChallengeCategory;
    targetUrl: string;
    statement: string;
    extra: Record<string, string>;
  }) => {
    const { extra, ...main } = payload;
    if (challengeModalState.editMode && activeChallenge) {
      return apply(api.update(activeChallenge.id, { ...main, ...extra }), 'Challenge updated');
    }
    try {
      const { state, id } = await api.create(
        payload.name,
        payload.category,
        payload.targetUrl,
        payload.statement,
      );
      setWorkspace({ ...state, activeChallengeId: id });
      // Open what was just made: from the home screen it would otherwise only appear in the list.
      setHome(false);
      setLive('');
      setPendingPrompt('');
      replaceChallengeInState(await api.update(id, extra));
      showToast(`Created "${payload.name}"`);
      return true;
    } catch (e) {
      showToast(String(e));
      return false;
    }
  };

  const handleSaveNotes = useCallback(
    async (id: string, notes: string) => apply(api.update(id, { notes })),
    [apply]
  );

  const handleAddFlag = async (value: string, source: string) => {
    if (activeChallenge) await apply(api.addFlag(activeChallenge.id, value, source), `Recorded ${value}`);
  };

  const handleDecodeCipher = async (payload: string, method: string) => {
    if (!activeChallenge) return { methodUsed: method, decoded: '' };
    try {
      const data = await api.decode(activeChallenge.id, payload, method);
      replaceChallengeInState(data.challenge);
      return data.decoded;
    } catch (e) {
      return { methodUsed: method, decoded: String(e) };
    }
  };

  const handleCopyText = async (val: string) => {
    try {
      await navigator.clipboard.writeText(val);
      showToast(`Copied ${val}`);
    } catch {
      showToast('Copy unavailable');
    }
  };

  const openStudioTab = (tab: StudioTab) => {
    setActiveTab(tab);
    setStudioOpen(true);
  };

  const openLink = (url: string) => {
    setBrowserRequest((old) => ({ url, n: (old?.n ?? 0) + 1 }));
    openStudioTab('browser');
  };

  useEffect(() => {
    if (home) return;
    const key = (e: KeyboardEvent) => {
      const pane = paneForKey(e);
      if (!pane) return;
      e.preventDefault();
      e.stopPropagation();
      openStudioTab(pane);
    };
    // Before the terminal sees it.
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [home]);

  /** Bring a waiting command's Approve button into view. */
  const showWaiting = (w: Waiting) => {
    if (w.where === 'plan') return openStudioTab('investigate');
    document.querySelector(`[data-approval="${CSS.escape(w.id)}"]`)?.scrollIntoView({ block: 'center' });
  };

  const onConnectionChange = (state: { current: string | null }) => {
    if (state.current !== host) {
      setWorkspace(null);
      setHost(state.current);
    }
  };

  if (!workspace || !activeChallenge) {
    return (
      <div className="h-screen w-screen bg-[#030504] text-emerald-300 font-mono text-xs flex items-center justify-center">
        <div className="space-y-3 text-center">
          <div>{failure || 'Opening Phantom...'}</div>
          {failure && host && (
            <button
              type="button"
              className="underline"
              onClick={() => api.useHost(null).then(() => { setFailure(''); setHost(null); })}
            >
              Work on this computer instead
            </button>
          )}
        </div>
      </div>
    );
  }

  const studioShown = studioOpen && !home;
  // The right bar stays unless the workbench is expanded, or there is no room for chat, workbench and bar.
  const left = sidebarOpen ? sidebarWidth : 0;
  // Opening the left sidebar never takes the right bar away: the workbench gives way instead.
  const barShown = barOpen && !(studioShown && studioMax);
  const barWidth = barShown ? UTIL_WIDTH : 0;
  const maxStudio = Math.max(320, windowWidth - left - 360 - 8 - barWidth);
  // What is going on right now, in words, for the side card.
  const lastLine = (text: string) => text.trim().split('\n').filter(Boolean).pop()?.slice(0, 160);
  const tasks: StageTask[] = [];
  if (demoVoice?.tasks) tasks.push(...demoVoice.tasks);
  if (resolvingApprovalId) {
    const a = activeChallenge.messages.find((m) => m.approval?.id === resolvingApprovalId)?.approval;
    tasks.push({ id: 'tool', label: a ? `Running ${a.commandPreview}` : 'Running the command', detail: lastLine(live) });
  } else if (running) {
    tasks.push({ id: 'tool', label: runningTool ? 'Running a tool' : 'Working', detail: lastLine(live) });
  }
  for (const w of activeChallenge.squadWorkers) {
    if (w.status === 'running' || w.status === 'waiting_approval') {
      tasks.push({
        id: w.id,
        label: w.role,
        detail: w.task,
        progress: w.progress > 1 ? w.progress / 100 : w.progress,
        waiting: w.status === 'waiting_approval',
      });
    }
  }
  // A check with several steps: how far along it is.
  const steps = home ? [] : activeChallenge.experiments;
  const check = checkProgress(steps);
  if (check) {
    tasks.push({ id: 'check', label: `Check: ${check.settled} of ${check.total} steps`, detail: check.next, progress: check.progress });
  }
  const working = tasks.length > 0;
  if (isBusy && !working) tasks.push({ id: 'think', label: 'Thinking it through', detail: undefined });
  // Agents and tools at work move the orb to the side. Talking with it fills the screen.
  const stageMode = working ? (voiceOn || !barShown ? 'dock' : 'hidden') : voiceOn ? 'takeover' : 'hidden';
  const stageState: VoiceOrbState = demoVoice?.state ?? (voice.voiceOn ? voice.orbState : orbInfo.state);
  const stageCaption = demoVoice?.caption ?? (voice.voiceOn ? voice.caption : orbInfo.caption) ?? '';

  const toggleVoice = () => (voice.voiceOn ? voice.stop() : voice.start());

  // The chat keeps at least 360 px where the window allows: the tools panel takes at most what is left.
  const newChat = () => {
    setHome(true);
    setStudioMax(false);
    setLive('');
    setPendingPrompt('');
  };
  const studioSize = studioMax ? windowWidth - (sidebarOpen ? sidebarWidth + 4 : 0) : Math.min(studioWidth, maxStudio);

  return (
    <div className="relative h-screen w-screen flex flex-col bg-slate-50 dark:bg-[#0a0e0d] text-slate-900 dark:text-slate-100 text-[13.5px] antialiased selection:bg-emerald-500/30">
      {/* Drag & Drop Artifact Overlay */}
      {dragActive && (
        <div data-covers className="fixed inset-0 z-50 bg-slate-950/90 border-2 border-dashed border-emerald-500 m-3 rounded-2xl flex flex-col items-center justify-center pointer-events-none">
          <div className="w-12 h-12 rounded-2xl bg-emerald-950/80 border border-emerald-500/50 flex items-center justify-center text-emerald-400 mb-3">
            <CloudUpload className="w-6 h-6" />
          </div>
          <p className="text-sm font-semibold text-emerald-100">Drop a challenge file</p>
          <p className="text-xs text-emerald-400/80 mt-1 font-mono">
            SHA-256, file type, strings and entropy, worked out on this computer
          </p>
        </div>
      )}

      <TitleBar
        title={home ? 'Phantom' : `${activeChallenge.name} · ${activeChallenge.category}`}
        sidebarOpen={sidebarOpen}
        studioOpen={studioOpen && !home}
        onToggleSidebar={() => setSidebarOpen((v) => !v)}
        onToggleStudio={() => setStudioOpen((v) => !v)}
        barOpen={barOpen}
        onToggleBar={() => setBarOpen((v) => !v)}
        alwaysOn={voice.alwaysOn}
        wakePhrase={voice.wakePhrase}
        mic={voice.mic}
        onToggleAlwaysOn={() => voice.setAlwaysOn(!voice.alwaysOn)}
      />

      <div className="flex-1 min-h-0 flex">
      {sidebarOpen && (
        <>
          <Sidebar
            challenges={workspace.challenges}
            activeChallengeId={home ? '' : activeChallenge.id}
            busyChallengeId={busyChatId}
            width={sidebarWidth}
            onSelectChallenge={handleSelectChallenge}
            onArchive={(id) => retire(id, 'archive')}
            onDelete={(id) => retire(id, 'delete')}
            onOpenNewChallenge={() => setChallengeModalState({ open: true, editMode: false })}
            onOpenSettings={() => setShowSettings(true)}
          />
          <ResizeHandle label="Resize the sidebar" onDrag={(dx) => setSidebarWidth((w) => w + dx)} />
        </>
      )}

      {/* Hidden, not removed, while the panel is expanded: a reply being written is kept. */}
      <div className={studioShown && studioMax ? 'hidden' : 'contents'}>
      <ChatCommandPane
        theme={theme}
        activeChallenge={activeChallenge}
        modelId={modelId}
        isBusy={isBusy}
        resolvingApprovalId={resolvingApprovalId}
        pendingPrompt={pendingPrompt}
        live={live}
        home={home}
        onNewChat={newChat}
        barHidden={!barShown}
        voiceOn={voiceOn}
        onToggleVoice={toggleVoice}
        onOrbState={(state, caption) => setOrbInfo((o) => (o.state === state && o.caption === caption ? o : { state, caption }))}
        orbElsewhere={stageMode !== 'hidden'}
        orbLevelRef={stageLevel}
        onOpenStudioTab={openStudioTab}
        onSelectModel={setModelId}
        onOpenChallengeModal={(editMode) => setChallengeModalState({ open: true, editMode })}
        onSendCommand={(prompt, web) => handleSendCommand(prompt, undefined, web)}
        onOpenLink={openLink}
        investigationShown={studioShown && activeTab === 'investigate'}
        onStop={() => api.stop().catch((e) => showToast(String(e)))}
        onResolveApproval={handleResolveApproval}
        onChooseScan={(depth) => {
          if (activeChallenge) apply(api.scanPlan(activeChallenge.id, depth), 'Steps are waiting for your approval in Plan').then((ok) => ok && openStudioTab('investigate'));
        }}
        onVerifyTarget={(answer) => {
          if (activeChallenge) apply(api.verifyTarget(activeChallenge.id, answer));
        }}
        onPickFile={handlePickFile}
        onOpenInBench={(program, args) => api.openBench(program, args).catch((e) => showToast(String(e)))}
        onOpenScreenCapture={() => setShowCaptureModal(true)}
        onConnectionChange={onConnectionChange}
      />
      </div>

      {studioShown && (
        <>
          {!studioMax && (
            <ResizeHandle label="Resize the tools panel" onDrag={(dx) => setStudioWidth((w) => Math.min(maxStudio, w) - dx)} />
          )}
          <div style={{ width: studioSize }} className="shrink-0 h-full min-w-0">
            <ExecutionStudio
              maximized={studioMax}
              browserRequest={browserRequest}
              onToggleMaximized={() => setStudioMax((v) => !v)}
              onClose={() => {
                setStudioMax(false);
                setStudioOpen(false);
              }}
              challenge={activeChallenge}
              activeTab={activeTab}
              theme={theme}
              modelId={modelId}
              isBusy={isBusy}
              isFetching={isFetchingUrl}
              onSwitchTab={setActiveTab}
              onFetchUrl={handleFetchUrl}
              onWork={work}
              onUpdate={replaceChallengeInState}
              onToast={showToast}
              onFlagState={(value, state) => apply(api.record('flag_state', { id: activeChallenge.id, value, state }))}
              live={live}
              running={running}
              onTriage={() => runTool(() => api.triage(activeChallenge.id), 'Triage finished')}
              onRun={(line) => runTool(() => api.run(activeChallenge.id, line), 'Command finished')}
              onStop={() => api.stop().catch((e) => showToast(String(e)))}
              onSaveNotes={handleSaveNotes}
              onAddFlag={handleAddFlag}
              onDecodeCipher={handleDecodeCipher}
              onCopyText={handleCopyText}
            />
          </div>
        </>
      )}

      {barShown && (
        <UtilBar
          modelId={modelId}
          connected={connected}
          onSelectModel={setModelId}
          onConnectionChange={onConnectionChange}
          onCapture={() => setShowCaptureModal(true)}
          onControl={() => setShowControl(true)}
          onBench={() => api.openBench().catch((e) => showToast(String(e)))}
          onBackend={() => setShowBackendModal(true)}
          footer={<AgentsMap nodes={nodesOf(tasks, home ? [] : activeChallenge.experiments)} />}
        >
          <RightNow
            label={activityLabel({ thinking: isBusy, running, runningTool, approving: resolvingApprovalId !== null, fetching: isFetchingUrl })}
            output={running || resolvingApprovalId ? newestLine(live) : ''}
            // The one being run is no longer waiting.
            waiting={home ? [] : waitingFor(activeChallenge).filter((w) => w.id !== resolvingApprovalId)}
            onStop={() => api.stop().catch((e) => showToast(String(e)))}
            onShow={showWaiting}
          />
          {!home && <Outputs challengeId={activeChallenge.id} onToast={showToast} />}
          {!home && <FlagsFound challenge={activeChallenge} onCopy={handleCopyText} onManage={() => openStudioTab('flags')} />}
          {!home && (
            <ThisChallenge
              challenge={activeChallenge}
              onEdit={() => setChallengeModalState({ open: true, editMode: true })}
              onOpenTarget={openLink}
              onCopy={handleCopyText}
            />
          )}
        </UtilBar>
      )}
      </div>

      <Subtitles on={voice.voiceOn && stageMode !== 'takeover'} heard={voice.heard} said={voice.said} />
      <VoiceStage
        mode={stageMode}
        state={stageState}
        caption={stageCaption || (stageMode === 'dock' ? 'Working…' : 'Listening…')}
        theme={theme}
        tasks={tasks}
        transcript={demoVoice?.transcript ?? (voice.voiceOn ? voice.heard : undefined)}
        said={voice.voiceOn ? voice.said : undefined}
        mood={voice.mood}
        bargeIn={voice.bargeIn}
        muted={voice.muted}
        onToggleMute={voice.toggleMute}
        onToggleTheme={() => setLight((v) => !v)}
        onStartVoice={voice.start}
        onStop={() => api.stop().catch((e) => showToast(String(e)))}
        onEndVoice={voice.stop}
        dockOffsetRight={(studioShown && !studioMax ? studioSize + 8 : 0) + barWidth}
      />

      {/* Modals */}
      <ScreenCaptureModal
        open={showCaptureModal}
        challenge={activeChallenge}
        onClose={() => setShowCaptureModal(false)}
        onSendCapture={(note, image) => handleSendCommand(note, image)}
        local={modelId !== 'claude'}
      />

      <ChallengeModal
        open={challengeModalState.open}
        editMode={challengeModalState.editMode}
        activeChallenge={activeChallenge}
        onClose={() => setChallengeModalState({ open: false, editMode: false })}
        onSave={handleSaveChallengeForm}
      />

      <SettingsModal
        open={showSettings}
        onClose={() => setShowSettings(false)}
        dark={theme === 'dark'}
        onToggleTheme={() => setLight((v) => !v)}
        greetOn={greetOn}
        onToggleGreet={() => setGreetOn((v) => !v)}
        modelId={modelId}
        onSelectModel={setModelId}
        voice={voice}
        onToast={showToast}
        // The list comes back from the backend; the chat that is open stays open.
        onWorkspace={(state) =>
          setWorkspace((prev) => ({ ...state, activeChallengeId: prev && state.challenges.some((c) => c.id === prev.activeChallengeId) ? prev.activeChallengeId : state.activeChallengeId }))
        }
      />

      <ControlModal
        open={showControl}
        onClose={closeControl}
        local={modelId !== 'claude'}
        onAsk={(question) => handleSendCommand(question, undefined, false, undefined, true)}
      />

      <BackendStatusModal open={showBackendModal} onClose={() => setShowBackendModal(false)} />

      <SecurityGuard />

      {/* Toast Notification */}
      {toastMsg && (
        <div data-covers role="status" className="fixed bottom-16 left-14 z-50 max-w-md px-3.5 py-2 rounded-xl bg-white dark:bg-[#0f1513] border border-emerald-500/50 text-emerald-700 dark:text-emerald-300 text-xs font-mono font-medium shadow-lg flex items-center gap-2">
          <span className="w-2 h-2 rounded-full bg-emerald-500" />
          <span>{toastMsg}</span>
        </div>
      )}
    </div>
  );
}
