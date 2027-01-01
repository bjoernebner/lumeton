import {
  FORMAT_VERSION,
  type Ack,
  type Catalog,
  type ConsoleMessage,
  type FixtureFileMode,
  type LiveMessage,
  type ServerMessage,
  type SessionCommand,
  type ShowEdit,
  type ShowMessage,
  type OutsideTempoEvent,
  type ProgramControlEvent,
  type SourceOffer,
} from './wireTypes';

type ClientCommand = ShowEdit | SessionCommand;

export type CommandOp = ClientCommand['op'];
export type CommandBody<Op extends CommandOp> = Extract<ClientCommand, { op: Op }>['body'];

type ErrorMessage = Extract<ServerMessage, { type: 'error' }>;
export type AudioMessage = Extract<ServerMessage, { type: 'audio' }>;
export type LibraryMessage = Extract<ServerMessage, { type: 'library' }>;
export type LibraryEffectMessage = Extract<ServerMessage, { type: 'libraryEffect' }>;
export type LibraryFixtureTypeMessage = Extract<ServerMessage, { type: 'libraryFixtureType' }>;
export type LibraryStageMessage = Extract<ServerMessage, { type: 'libraryStage' }>;

/** In the order of arrival, except `onLive`. */
export interface EngineListener {
  onCatalog: (catalog: Catalog) => void;
  onShow: (message: ShowMessage) => void;
  /** Every live message as it arrives, also in a window that is covered or minimized and draws no frames. */
  onLiveArrived: (live: LiveMessage) => void;
  /** The newest live message, once per screen frame. */
  onLive: (live: LiveMessage) => void;
  onAudio: (audio: AudioMessage) => void;
  onLibrary: (listing: LibraryMessage) => void;
  /** Answers `library.read`. */
  onLibraryEffect: (message: LibraryEffectMessage) => void;
  /** Answers `library.read`. */
  onLibraryFixtureType: (message: LibraryFixtureTypeMessage) => void;
  /** Answers `library.read`. */
  onLibraryStage: (message: LibraryStageMessage) => void;
  onProgramControl: (event: ProgramControlEvent) => void;
  onOutsideTempo: (event: OutsideTempoEvent) => void;
  /**
   * A line for the Log from an ack or a list of DMX modes. Comes before `onRejected` and `onAck` of the same
   * command.
   */
  onAckLog: (line: string) => void;
  /** Comes before the `onAck` of the same command. */
  onRejected: (error: string) => void;
  onEngineError: (error: ErrorMessage) => void;
  /** For a message the UI could not read, once per distinct error. */
  onWireError: (message: string) => void;
  /** Commands in flight never get their ack. */
  onClose: () => void;
}

/**
 * A WebSocket to the engine. Engine and UI ship together and share the types in `wireTypes.ts`, so a message
 * with the right format version is not checked further.
 */
export class EngineConnection {
  private readonly socket: WebSocket;
  private readonly ackWaiters = new Map<string, (ack: Ack) => void>();
  private readonly offerWaiters = new Map<
    string,
    (offers: SourceOffer[], present: boolean) => void
  >();
  private readonly modeWaiters = new Map<string, (modes: FixtureFileMode[]) => void>();
  // A broken live stream would repeat its error every frame.
  private readonly reportedWireErrors = new Set<string>();
  private requestCount = 0;
  private pendingLive: LiveMessage | null = null;
  private liveFrame = 0;
  private closed = false;
  private readonly listener: EngineListener;

  constructor(url: string, listener: EngineListener) {
    this.listener = listener;
    this.socket = new WebSocket(url);
    this.socket.onmessage = (event) => {
      if (typeof event.data === 'string') this.receive(event.data);
    };
    this.socket.onclose = () => this.finish();
  }

  /**
   * `onAck` gets the answer, accepted or not. A `gesture` edit becomes an undo step when the gesture ends.
   * Returns false when the socket is not open.
   */
  sendCommand<Op extends CommandOp>(
    op: Op,
    body: CommandBody<Op>,
    onAck?: (ack: Ack) => void,
    gesture = false,
  ): boolean {
    const requestId = this.nextRequestId();
    if (!this.send({ type: 'command', requestId, op, body, ...(gesture ? { gesture } : {}) }))
      return false;
    if (onAck) this.ackWaiters.set(requestId, onAck);
    return true;
  }

  /**
   * Asks for the DMX modes of a fixture file. `onModes` gets them, `onRefused` hears a refusal, which also goes
   * to the Log. Returns false when the socket is not open.
   */
  readFileModes(
    body: CommandBody<'fixtureType.readFileModes'>,
    onModes: (modes: FixtureFileMode[]) => void,
    onRefused?: (ack: Ack) => void,
  ): boolean {
    const requestId = this.nextRequestId();
    const op = 'fixtureType.readFileModes';
    if (!this.send({ type: 'command', requestId, op, body })) return false;
    this.modeWaiters.set(requestId, onModes);
    if (onRefused) this.ackWaiters.set(requestId, onRefused);
    return true;
  }

  /**
   * Asks what the source file of a fixture type offers. `onOffers` gets the answer; a refusal goes to the
   * Log. Returns false when the socket is not open.
   */
  readSourceOffers(
    body: CommandBody<'fixtureType.readSourceOffers'>,
    onOffers: (offers: SourceOffer[], present: boolean) => void,
  ): boolean {
    const requestId = this.nextRequestId();
    const op = 'fixtureType.readSourceOffers';
    if (!this.send({ type: 'command', requestId, op, body })) return false;
    this.offerWaiters.set(requestId, onOffers);
    return true;
  }

  private nextRequestId(): string {
    this.requestCount += 1;
    return `ui-${this.requestCount}`;
  }

  sendConsole(body: ConsoleMessage): boolean {
    return this.send({ type: 'console', body });
  }

  /** Without telling the listener. */
  close() {
    this.closed = true;
    this.stopLive();
    this.socket.close();
  }

  private send(message: object): boolean {
    if (this.socket.readyState !== WebSocket.OPEN) return false;
    this.socket.send(JSON.stringify({ formatVersion: FORMAT_VERSION, ...message }));
    return true;
  }

  private finish() {
    this.ackWaiters.clear();
    this.offerWaiters.clear();
    this.modeWaiters.clear();
    this.stopLive();
    if (this.closed) return;
    this.closed = true;
    this.listener.onClose();
  }

  private stopLive() {
    if (this.liveFrame) cancelAnimationFrame(this.liveFrame);
    this.liveFrame = 0;
    this.pendingLive = null;
  }

  private reportWireError(message: string) {
    if (this.reportedWireErrors.has(message)) return;
    this.reportedWireErrors.add(message);
    this.listener.onWireError(message);
  }

  private receive(raw: string) {
    if (this.closed) return;
    let message: ServerMessage & { formatVersion: unknown };
    try {
      message = JSON.parse(raw);
    } catch {
      this.reportWireError('Engine message is not JSON.');
      return;
    }
    if (message.formatVersion !== FORMAT_VERSION) {
      this.reportWireError(
        `Engine wire format ${String(message.formatVersion)} is not ${FORMAT_VERSION}.`,
      );
      return;
    }
    this.dispatch(message);
  }

  private dispatch(message: ServerMessage) {
    const listener = this.listener;
    switch (message.type) {
      case 'catalog':
        listener.onCatalog(message);
        return;
      case 'show':
        listener.onShow(message);
        return;
      case 'live':
        listener.onLiveArrived(message);
        // Several live messages may arrive between two screen frames; only the newest is drawn.
        this.pendingLive = message;
        if (!this.liveFrame) this.liveFrame = requestAnimationFrame(() => this.flushLive());
        return;
      case 'audio':
        listener.onAudio(message);
        return;
      case 'programControl':
        listener.onProgramControl(message);
        return;
      case 'outsideTempo':
        listener.onOutsideTempo(message);
        return;
      case 'library':
        listener.onLibrary(message);
        return;
      case 'libraryEffect':
        // The answer replaces the ack.
        this.ackWaiters.delete(message.requestId);
        listener.onLibraryEffect(message);
        return;
      case 'libraryFixtureType':
        // The answer replaces the ack.
        this.ackWaiters.delete(message.requestId);
        listener.onLibraryFixtureType(message);
        return;
      case 'libraryStage':
        // The answer replaces the ack.
        this.ackWaiters.delete(message.requestId);
        listener.onLibraryStage(message);
        return;
      case 'fixtureTypeSourceOffers':
        // The answer replaces the ack.
        this.ackWaiters.delete(message.requestId);
        for (const line of message.log) listener.onAckLog(line);
        this.offerWaiters.get(message.requestId)?.(message.offers, message.present);
        this.offerWaiters.delete(message.requestId);
        return;
      case 'fixtureTypeFileModes':
        // The answer replaces the ack.
        this.ackWaiters.delete(message.requestId);
        for (const line of message.log) listener.onAckLog(line);
        this.modeWaiters.get(message.requestId)?.(message.modes);
        this.modeWaiters.delete(message.requestId);
        return;
      case 'ack':
        this.settle(message);
        return;
      case 'error':
        listener.onEngineError(message);
        return;
    }
  }

  private flushLive() {
    this.liveFrame = 0;
    const live = this.pendingLive;
    this.pendingLive = null;
    if (live) this.listener.onLive(live);
  }

  private settle(ack: Ack) {
    for (const line of ack.log) this.listener.onAckLog(line);
    if (!ack.ok) this.listener.onRejected(ack.error ?? 'The engine rejected a command.');
    const waiter = this.ackWaiters.get(ack.requestId);
    this.ackWaiters.delete(ack.requestId);
    this.offerWaiters.delete(ack.requestId);
    this.modeWaiters.delete(ack.requestId);
    waiter?.(ack);
  }
}
