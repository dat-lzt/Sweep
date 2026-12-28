import { defineStore } from "pinia";
import { ref } from "vue";
import type { DoctorReport } from "@sweep/contracts";
import * as api from "../lib/api";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { useSweepStore } from "./sweep";

export const useDoctorStore = defineStore("doctor", () => {
  const open = ref(false);
  const loading = ref(false);
  const report = ref<DoctorReport | null>(null);

  async function generate(): Promise<DoctorReport | null> {
    open.value = true;
    if (loading.value) return report.value;
    loading.value = true;
    try {
      const next = await api.doctorGenerateReport();
      report.value = next;
      return next;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return null;
    } finally {
      loading.value = false;
    }
  }

  async function copyMarkdown(): Promise<boolean> {
    if (!report.value) return false;
    try {
      await navigator.clipboard.writeText(report.value.markdown);
      useSweepStore().showToast(t("doctor.copied"));
      return true;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return false;
    }
  }

  async function exportMarkdown(): Promise<boolean> {
    if (!report.value || !api.inTauri()) return false;
    try {
      const savePath = await api.pickTextSavePath("sweep-doctor-report.md", "Markdown", ["md"]);
      if (!savePath) return false;
      await api.exportTextFile(savePath, report.value.markdown);
      useSweepStore().showToast(t("doctor.exported"));
      return true;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return false;
    }
  }

  function close(): void {
    open.value = false;
  }

  return {
    open,
    loading,
    report,
    generate,
    copyMarkdown,
    exportMarkdown,
    close,
  };
});
