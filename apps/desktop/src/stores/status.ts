import { defineStore } from "pinia";
import { ref } from "vue";
import type { ProcessEntry, ProcessSortKey, StatusSnapshot } from "@sweep/contracts";
import * as api from "../lib/api";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { useSweepStore } from "./sweep";

const MAX_HISTORY = 30;
const POLL_INTERVAL_MS = 2000;

export interface KillModalState {
  open: boolean;
  process: ProcessEntry | null;
  force: boolean;
}

function pushSample(buffer: number[], value: number): number[] {
  return [...buffer, value].slice(-MAX_HISTORY);
}

export const useStatusStore = defineStore("status", () => {
  const snapshot = ref<StatusSnapshot | null>(null);
  const cpuHistory = ref<number[]>([]);
  const gpuHistory = ref<number[]>([]);
  const rxHistory = ref<number[]>([]);
  const txHistory = ref<number[]>([]);
  const processes = ref<ProcessEntry[]>([]);
  const staleDevProcesses = ref<ProcessEntry[]>([]);
  const staleModalOpen = ref(false);
  const sortKey = ref<ProcessSortKey>("memory");
  const sortAsc = ref(false);
  const searchQuery = ref("");
  const killModal = ref<KillModalState>({
    open: false,
    process: null,
    force: false,
  });
  const refreshTimer = ref<ReturnType<typeof setInterval> | null>(null);
  const killing = ref(false);

  let snapshotInFlight = false;
  let processesInFlight = false;
  let processesDirty = false;
  let pollSessionId = 0;
  let unlistenTick: (() => void) | null = null;

  function applySnapshot(next: StatusSnapshot): void {
    snapshot.value = next;
    cpuHistory.value = pushSample(cpuHistory.value, next.cpu.usagePercent);
    if (typeof next.gpu?.usagePercent === "number") {
      gpuHistory.value = pushSample(gpuHistory.value, next.gpu.usagePercent);
    }
    rxHistory.value = pushSample(rxHistory.value, next.network.rxBytesPerSec);
    txHistory.value = pushSample(txHistory.value, next.network.txBytesPerSec);
  }

  async function refreshSnapshot(): Promise<void> {
    if (snapshotInFlight) return;
    snapshotInFlight = true;
    try {
      const next = await api.statusSnapshot();
      applySnapshot(next);
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    } finally {
      snapshotInFlight = false;
    }
  }

  async function refreshProcesses(): Promise<void> {
    if (processesInFlight) {
      processesDirty = true;
      return;
    }
    processesInFlight = true;
    try {
      do {
        processesDirty = false;
        processes.value = await api.statusListProcesses(
          sortKey.value,
          sortAsc.value,
          searchQuery.value,
        );
      } while (processesDirty);
    } catch (err) {
      processesDirty = false;
      useSweepStore().showToast(formatError(err));
    } finally {
      processesInFlight = false;
    }
  }

  function setSort(key: ProcessSortKey): void {
    if (sortKey.value === key) {
      sortAsc.value = !sortAsc.value;
    } else {
      sortKey.value = key;
      sortAsc.value = key === "name" || key === "pid";
    }
    void refreshProcesses();
  }

  async function openStaleDev(): Promise<void> {
    staleModalOpen.value = true;
    try {
      staleDevProcesses.value = await api.statusListStaleDevProcesses();
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    }
  }

  function closeStaleDev(): void {
    staleModalOpen.value = false;
  }

  function requestKill(proc: ProcessEntry, force = false): void {
    if (proc.protected) {
      useSweepStore().showToast(t("status.protectedProcess"));
      return;
    }
    killModal.value = {
      open: true,
      process: proc,
      force,
    };
  }

  function cancelKill(): void {
    killModal.value = {
      open: false,
      process: null,
      force: false,
    };
  }

  async function confirmKill(): Promise<void> {
    const proc = killModal.value.process;
    if (!killModal.value.open || !proc || killing.value) return;
    if (proc.protected) {
      useSweepStore().showToast(t("status.protectedProcess"));
      cancelKill();
      return;
    }
    const force = killModal.value.force;
    killing.value = true;
    try {
      await api.statusKillProcess(proc.pid, force);
      processes.value = processes.value.filter((entry) => entry.pid !== proc.pid);
      staleDevProcesses.value = staleDevProcesses.value.filter((entry) => entry.pid !== proc.pid);
      cancelKill();
      void refreshProcesses();
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    } finally {
      killing.value = false;
    }
  }

  function startPolling(): void {
    if (refreshTimer.value !== null) return;
    const sessionId = pollSessionId + 1;
    pollSessionId = sessionId;

    void refreshSnapshot();
    void refreshProcesses();

    if (api.inTauri()) {
      void api.onStatusTick((payload) => {
        if (pollSessionId !== sessionId) return;
        applySnapshot(payload);
      }).then((unlisten) => {
        if (pollSessionId !== sessionId) {
          unlisten();
          return;
        }
        unlistenTick = unlisten;
      }).catch(() => {});
    }

    refreshTimer.value = setInterval(() => {
      if (typeof document !== "undefined" && document.hidden) return;
      void refreshSnapshot();
      void refreshProcesses();
    }, POLL_INTERVAL_MS);
  }

  function stopPolling(): void {
    pollSessionId += 1;
    if (refreshTimer.value !== null) {
      clearInterval(refreshTimer.value);
      refreshTimer.value = null;
    }
    if (unlistenTick) {
      unlistenTick();
      unlistenTick = null;
    }
  }

  return {
    snapshot,
    cpuHistory,
    gpuHistory,
    rxHistory,
    txHistory,
    processes,
    staleDevProcesses,
    staleModalOpen,
    sortKey,
    sortAsc,
    searchQuery,
    killModal,
    killing,
    refreshTimer,
    refreshSnapshot,
    refreshProcesses,
    setSort,
    openStaleDev,
    closeStaleDev,
    requestKill,
    confirmKill,
    cancelKill,
    startPolling,
    stopPolling,
  };
});
