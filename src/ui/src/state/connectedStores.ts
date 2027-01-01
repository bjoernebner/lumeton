import { createContext, useContext } from 'react';
import { create, useStore } from 'zustand';
import { useShallow } from 'zustand/react/shallow';
import { isDesktopApp } from '../lib/desktopApp';
import type { RemoteCodeAnswer } from '../lib/remoteCode';
import type { ParameterSample } from '../protocol/wireTypes';
import {
  groupsBlendedOut,
  liveMixerValue,
  shownMixerValue,
  trackControlDrafts,
  type ControlDrafts,
  type MixerTarget,
} from '../show/liveControls';
import { allGroups } from '../show/showLookup';
import type { EngineState, EngineStore } from './engineStore';
import type { LiveState, LiveStore } from './liveStore';

/** The stores of one connection, created after the engine's greeting. */
export interface ConnectedStores {
  readonly engine: EngineStore;
  readonly live: LiveStore;
}

interface ConnectionState {
  /** Null until the greeting and the first live message have arrived, and again after the socket closed. */
  stores: ConnectedStores | null;
  /**
   * What Lumeton is doing while it starts, null once the engine listens. Undefined until the desktop shell has
   * told it.
   */
  startLine: string | null | undefined;
  /** Since the page opened or lost its connection. */
  attemptFailed: boolean;
  /** Takes the code while the host asks for it, else null. The page then connects by itself. */
  enterCode: ((code: string) => Promise<RemoteCodeAnswer>) | null;
}

export const useConnectionStore = create<ConnectionState>(() => ({
  stores: null,
  startLine: isDesktopApp ? undefined : null,
  attemptFailed: false,
  enterCode: null,
}));

/** For code outside React. Null while not connected. */
export function connectedStores(): ConnectedStores | null {
  return useConnectionStore.getState().stores;
}

/**
 * Every subtree keeps the stores it was rendered with, so a component that is about to unmount never reads a
 * missing show.
 */
export const ConnectedStoresContext = createContext<ConnectedStores | null>(null);

function useConnectedStores(): ConnectedStores {
  const stores = useContext(ConnectedStoresContext);
  // Only a component outside of `ConnectedStoresContext` gets here, which is a bug.
  if (!stores)
    throw new Error(
      'A component that reads engine state is rendered outside ConnectedStoresContext.',
    );
  return stores;
}

/** Reads what the engine has published. */
export function useEngineStore<T>(select: (state: EngineState) => T): T {
  return useStore(useConnectedStores().engine, select);
}

/** Reads the live stream. */
export function useLiveStore<T>(select: (state: LiveState) => T): T {
  return useStore(useConnectedStores().live, select);
}

/** For code that follows every frame without rendering. */
export function useLiveStoreApi(): LiveStore {
  return useConnectedStores().live;
}

/** Renders again only when one of the values changes. */
export function useTrackLiveControls(trackId: string): readonly ParameterSample[] {
  return useLiveStore(
    useShallow((s) => s.liveControls.filter((sample) => sample.trackId === trackId)),
  );
}

/**
 * The value of a mixer control: the local draft, else the live value, so a fader also follows a MIDI
 * controller.
 */
export function useShownMixerValue(target: MixerTarget, stored: number): number {
  const live = useLiveStore((s) => liveMixerValue(s.mixer, target));
  return useEngineStore((s) => shownMixerValue(target, live ?? stored, s.mixerDrafts));
}

/** Renders again only when one of the drafts changes. */
export function useTrackControlDrafts(trackId: string): ControlDrafts {
  return useEngineStore(useShallow((s) => trackControlDrafts(s.controlDrafts, trackId)));
}

/** Groups with their blend at 0. Does not render again for every step of a fader. */
export function useGroupsBlendedOut(): readonly string[] {
  return useEngineStore(useShallow((s) => groupsBlendedOut(allGroups(s.show), s.mixerDrafts)));
}
