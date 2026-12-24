/**
 * AudioManager: Handles audio playback and spatial audio
 */

/**
 * Audio source state
 */
export type AudioState = 'idle' | 'playing' | 'paused' | 'stopped';

/**
 * Audio source class
 */
export class AudioSource {
  private context: AudioContext;
  private source: AudioBufferSourceNode | null = null;
  private gainNode: GainNode;
  private pannerNode: PannerNode | null = null;
  private buffer: AudioBuffer | null = null;
  private state: AudioState = 'idle';
  private loop: boolean = false;
  private volume: number = 1;
  private playbackRate: number = 1;

  /**
   * Create a new AudioSource
   *
   * @param context - AudioContext
   */
  constructor(context: AudioContext) {
    this.context = context;
    this.gainNode = context.createGain();
    this.gainNode.connect(context.destination);
  }

  /**
   * Load audio from URL
   *
   * @param url - Audio URL
   * @returns Promise that resolves when audio is loaded
   */
  async loadFromURL(url: string): Promise<void> {
    const response = await fetch(url);
    const arrayBuffer = await response.arrayBuffer();
    this.buffer = await this.context.decodeAudioData(arrayBuffer);
  }

  /**
   * Load audio from AudioBuffer
   *
   * @param buffer - Audio buffer
   */
  loadFromBuffer(buffer: AudioBuffer): void {
    this.buffer = buffer;
  }

  /**
   * Play audio
   *
   * @param startTime - Start time (seconds)
   */
  play(startTime: number = 0): void {
    if (!this.buffer) return;

    // Stop current playback
    this.stop();

    // Create new source
    this.source = this.context.createBufferSource();
    this.source.buffer = this.buffer;
    this.source.loop = this.loop;
    this.source.playbackRate.value = this.playbackRate;

    // Connect nodes
    this.source.connect(this.gainNode);

    // Start playback
    this.source.start(0, startTime);
    this.state = 'playing';

    // Handle end event
    this.source.onended = () => {
      if (this.state === 'playing') {
        this.state = 'stopped';
      }
    };
  }

  /**
   * Pause audio
   */
  pause(): void {
    if (this.state === 'playing' && this.source) {
      this.source.stop();
      this.state = 'paused';
    }
  }

  /**
   * Resume audio
   */
  resume(): void {
    if (this.state === 'paused') {
      this.play();
    }
  }

  /**
   * Stop audio
   */
  stop(): void {
    if (this.source) {
      try {
        this.source.stop();
      } catch (e) {
        // Ignore error if already stopped
      }
      this.source.disconnect();
      this.source = null;
    }
    this.state = 'stopped';
  }

  /**
   * Set volume
   *
   * @param volume - Volume (0-1)
   */
  setVolume(volume: number): void {
    this.volume = Math.max(0, Math.min(1, volume));
    this.gainNode.gain.value = this.volume;
  }

  /**
   * Get volume
   *
   * @returns Volume
   */
  getVolume(): number {
    return this.volume;
  }

  /**
   * Set loop
   *
   * @param loop - Whether to loop
   */
  setLoop(loop: boolean): void {
    this.loop = loop;
    if (this.source) {
      this.source.loop = loop;
    }
  }

  /**
   * Get loop
   *
   * @returns Whether looping
   */
  getLoop(): boolean {
    return this.loop;
  }

  /**
   * Set playback rate
   *
   * @param rate - Playback rate
   */
  setPlaybackRate(rate: number): void {
    this.playbackRate = Math.max(0.1, Math.min(10, rate));
    if (this.source) {
      this.source.playbackRate.value = this.playbackRate;
    }
  }

  /**
   * Get playback rate
   *
   * @returns Playback rate
   */
  getPlaybackRate(): number {
    return this.playbackRate;
  }

  /**
   * Get state
   *
   * @returns Audio state
   */
  getState(): AudioState {
    return this.state;
  }

  /**
   * Get duration
   *
   * @returns Duration in seconds
   */
  getDuration(): number {
    return this.buffer ? this.buffer.duration : 0;
  }

  /**
   * Get current time
   *
   * @returns Current playback time in seconds
   */
  getCurrentTime(): number {
    // This is approximate - for precise timing, track start time
    return 0;
  }

  /**
   * Set position for spatial audio
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setPosition(x: number, y: number, z: number): void {
    if (!this.pannerNode) {
      this.pannerNode = this.context.createPanner();
      this.gainNode.disconnect();
      this.gainNode.connect(this.pannerNode);
      this.pannerNode.connect(this.context.destination);
    }

    this.pannerNode.positionX.value = x;
    this.pannerNode.positionY.value = y;
    this.pannerNode.positionZ.value = z;
  }

  /**
   * Set panner properties
   *
   * @param properties - Panner properties
   */
  setPannerProperties(properties: {
    panningModel?: PanningModelType;
    distanceModel?: DistanceModelType;
    refDistance?: number;
    maxDistance?: number;
    rolloffFactor?: number;
    coneInnerAngle?: number;
    coneOuterAngle?: number;
    coneOuterGain?: number;
  }): void {
    if (!this.pannerNode) {
      this.pannerNode = this.context.createPanner();
      this.gainNode.disconnect();
      this.gainNode.connect(this.pannerNode);
      this.pannerNode.connect(this.context.destination);
    }

    if (properties.panningModel) this.pannerNode.panningModel = properties.panningModel;
    if (properties.distanceModel) this.pannerNode.distanceModel = properties.distanceModel;
    if (properties.refDistance !== undefined) this.pannerNode.refDistance = properties.refDistance;
    if (properties.maxDistance !== undefined) this.pannerNode.maxDistance = properties.maxDistance;
    if (properties.rolloffFactor !== undefined) this.pannerNode.rolloffFactor = properties.rolloffFactor;
    if (properties.coneInnerAngle !== undefined) this.pannerNode.coneInnerAngle = properties.coneInnerAngle;
    if (properties.coneOuterAngle !== undefined) this.pannerNode.coneOuterAngle = properties.coneOuterAngle;
    if (properties.coneOuterGain !== undefined) this.pannerNode.coneOuterGain = properties.coneOuterGain;
  }

  /**
   * Destroy the audio source
   */
  destroy(): void {
    this.stop();
    this.gainNode.disconnect();
    if (this.pannerNode) {
      this.pannerNode.disconnect();
    }
  }
}

/**
 * AudioManager class for managing audio
 */
export class AudioManager {
  private context: AudioContext | null = null;
  private sources: Map<string, AudioSource> = new Map();
  private listenerPosition: { x: number; y: number; z: number } = { x: 0, y: 0, z: 0 };
  private masterVolume: number = 1;
  private masterGain: GainNode | null = null;

  /**
   * Initialize the audio manager
   */
  async initialize(): Promise<void> {
    if (this.context) return;

    this.context = new AudioContext();
    this.masterGain = this.context.createGain();
    this.masterGain.connect(this.context.destination);

    // Resume context if suspended
    if (this.context.state === 'suspended') {
      await this.context.resume();
    }
  }

  /**
   * Create an audio source
   *
   * @param name - Source name
   * @returns Audio source
   */
  createSource(name: string): AudioSource {
    if (!this.context) {
      throw new Error('AudioManager not initialized');
    }

    const source = new AudioSource(this.context);
    this.sources.set(name, source);
    return source;
  }

  /**
   * Get an audio source by name
   *
   * @param name - Source name
   * @returns Audio source or null
   */
  getSource(name: string): AudioSource | null {
    return this.sources.get(name) || null;
  }

  /**
   * Remove an audio source
   *
   * @param name - Source name
   */
  removeSource(name: string): void {
    const source = this.sources.get(name);
    if (source) {
      source.destroy();
      this.sources.delete(name);
    }
  }

  /**
   * Set master volume
   *
   * @param volume - Master volume (0-1)
   */
  setMasterVolume(volume: number): void {
    this.masterVolume = Math.max(0, Math.min(1, volume));
    if (this.masterGain) {
      this.masterGain.gain.value = this.masterVolume;
    }
  }

  /**
   * Get master volume
   *
   * @returns Master volume
   */
  getMasterVolume(): number {
    return this.masterVolume;
  }

  /**
   * Set listener position (for spatial audio)
   *
   * @param x - X coordinate
   * @param y - Y coordinate
   * @param z - Z coordinate
   */
  setListenerPosition(x: number, y: number, z: number): void {
    this.listenerPosition = { x, y, z };
    if (this.context && this.context.listener.positionX) {
      this.context.listener.positionX.value = x;
      this.context.listener.positionY.value = y;
      this.context.listener.positionZ.value = z;
    }
  }

  /**
   * Get listener position
   *
   * @returns Listener position
   */
  getListenerPosition(): { x: number; y: number; z: number } {
    return this.listenerPosition;
  }

  /**
   * Resume all audio contexts
   */
  async resume(): Promise<void> {
    if (this.context && this.context.state === 'suspended') {
      await this.context.resume();
    }
  }

  /**
   * Suspend all audio contexts
   */
  async suspend(): Promise<void> {
    if (this.context && this.context.state === 'running') {
      await this.context.suspend();
    }
  }

  /**
   * Check if audio manager is initialized
   *
   * @returns True if initialized
   */
  isInitialized(): boolean {
    return this.context !== null;
  }

  /**
   * Get audio context
   *
   * @returns Audio context or null
   */
  getContext(): AudioContext | null {
    return this.context;
  }

  /**
   * Destroy the audio manager
   */
  destroy(): void {
    // Destroy all sources
    for (const source of this.sources.values()) {
      source.destroy();
    }
    this.sources.clear();

    // Disconnect master gain
    if (this.masterGain) {
      this.masterGain.disconnect();
      this.masterGain = null;
    }

    // Close context
    if (this.context) {
      this.context.close();
      this.context = null;
    }
  }
}
