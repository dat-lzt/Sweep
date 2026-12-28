import type { DiskFileKind, DiskNode } from "@sweep/contracts";

export const OTHER_RECT_ID = "__other__";

export interface TreemapRect {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  isLowerBound: boolean;
  fileKind: DiskFileKind;
  x: number;
  y: number;
  w: number;
  h: number;
  isOther: boolean;
  otherCount: number;
}

interface TreemapItem {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  isLowerBound: boolean;
  fileKind: DiskFileKind;
  isOther: boolean;
  otherCount: number;
  area: number;
}

function compareBySizeDescPathAsc(
  a: { sizeBytes: number; path: string },
  b: { sizeBytes: number; path: string },
): number {
  if (a.sizeBytes !== b.sizeBytes) {
    return b.sizeBytes - a.sizeBytes;
  }
  if (a.path < b.path) return -1;
  if (a.path > b.path) return 1;
  return 0;
}

function clamp(value: number, min: number, max: number): number {
  if (value < min) return min;
  if (value > max) return max;
  return value;
}

function worstAspectRatio(rowMin: number, rowMax: number, rowSum: number, side: number): number {
  if (side <= 0 || rowSum <= 0 || rowMin <= 0) {
    return Number.POSITIVE_INFINITY;
  }
  const s2 = rowSum * rowSum;
  const w2 = side * side;
  const a = (w2 * rowMax) / s2;
  const b = s2 / (w2 * rowMin);
  return Math.max(a, b);
}

function nodeToItem(node: DiskNode): TreemapItem {
  return {
    id: node.id,
    name: node.name,
    path: node.path,
    isDir: node.isDir,
    sizeBytes: node.sizeBytes,
    isLowerBound: node.isLowerBound,
    fileKind: node.fileKind,
    isOther: false,
    otherCount: 0,
    area: 0,
  };
}

export function layoutSquarifiedTreemap(
  nodes: readonly DiskNode[],
  width: number,
  height: number,
  maxItems = 40,
): TreemapRect[] {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    return [];
  }
  const totalArea = width * height;
  if (!Number.isFinite(totalArea) || totalArea <= 0) {
    return [];
  }

  const realNodes: DiskNode[] = [];
  let hasOther = false;
  let otherSum = 0;
  let otherCount = 0;
  let otherLowerBound = false;

  for (const node of nodes) {
    if (!Number.isFinite(node.sizeBytes) || node.sizeBytes <= 0) continue;
    if (node.id === OTHER_RECT_ID) {
      hasOther = true;
      otherSum += node.sizeBytes;
      otherCount += node.itemCount > 0 ? node.itemCount : 1;
      if (node.isLowerBound) otherLowerBound = true;
    } else {
      realNodes.push(node);
    }
  }
  if (realNodes.length === 0 && !hasOther) {
    return [];
  }

  realNodes.sort(compareBySizeDescPathAsc);

  let items: TreemapItem[];
  const needsTruncation =
    maxItems >= 1 && realNodes.length + (hasOther ? 1 : 0) > maxItems;

  if (needsTruncation) {
    const keep = maxItems - 1;
    items = realNodes.slice(0, keep).map(nodeToItem);
    const tail = realNodes.slice(keep);
    for (const node of tail) {
      otherSum += node.sizeBytes;
      otherCount += 1;
      if (node.isLowerBound) otherLowerBound = true;
    }
    hasOther = true;
  } else {
    items = realNodes.map(nodeToItem);
  }

  if (hasOther) {
    items.push({
      id: OTHER_RECT_ID,
      name: "Other",
      path: OTHER_RECT_ID,
      isDir: false,
      sizeBytes: otherSum,
      isLowerBound: otherLowerBound,
      fileKind: "other",
      isOther: true,
      otherCount,
      area: 0,
    });
    items.sort(compareBySizeDescPathAsc);
  }

  const totalBytes = items.reduce((acc, item) => acc + item.sizeBytes, 0);
  if (!Number.isFinite(totalBytes) || totalBytes <= 0) {
    return [];
  }
  for (const item of items) {
    item.area = (item.sizeBytes / totalBytes) * totalArea;
  }

  const rects: TreemapRect[] = [];
  let rx = 0;
  let ry = 0;
  let rw = width;
  let rh = height;
  let idx = 0;

  while (idx < items.length) {
    const verticalStrip = rw >= rh;
    const shortSide = verticalStrip ? rh : rw;

    const rowStart = idx;
    const firstArea = items[idx].area;
    let rowSum = firstArea;
    let rowMin = firstArea;
    let rowMax = firstArea;
    idx += 1;

    while (idx < items.length && shortSide > 0) {
      const nextArea = items[idx].area;
      const curWorst = worstAspectRatio(rowMin, rowMax, rowSum, shortSide);
      const nextSum = rowSum + nextArea;
      const nextMin = Math.min(rowMin, nextArea);
      const nextMax = Math.max(rowMax, nextArea);
      const nextWorst = worstAspectRatio(nextMin, nextMax, nextSum, shortSide);
      if (nextWorst <= curWorst) {
        rowSum = nextSum;
        rowMin = nextMin;
        rowMax = nextMax;
        idx += 1;
      } else {
        break;
      }
    }

    const row = items.slice(rowStart, idx);
    const isLastRow = idx === items.length;

    if (verticalStrip) {
      const stripW = isLastRow ? rw : rh > 0 ? clamp(rowSum / rh, 0, rw) : 0;
      let cy = ry;
      const maxY = ry + rh;
      for (let k = 0; k < row.length; k += 1) {
        const item = row[k];
        const remH = Math.max(0, maxY - cy);
        const itemH =
          k + 1 === row.length
            ? remH
            : rowSum > 0
              ? clamp((item.area / rowSum) * rh, 0, remH)
              : 0;
        rects.push({
          id: item.id,
          name: item.name,
          path: item.path,
          isDir: item.isDir,
          sizeBytes: item.sizeBytes,
          isLowerBound: item.isLowerBound,
          fileKind: item.fileKind,
          x: rx,
          y: cy,
          w: stripW,
          h: itemH,
          isOther: item.isOther,
          otherCount: item.otherCount,
        });
        cy += itemH;
      }
      rx = Math.min(rx + stripW, width);
      rw = Math.max(0, width - rx);
    } else {
      const stripH = isLastRow ? rh : rw > 0 ? clamp(rowSum / rw, 0, rh) : 0;
      let cx = rx;
      const maxX = rx + rw;
      for (let k = 0; k < row.length; k += 1) {
        const item = row[k];
        const remW = Math.max(0, maxX - cx);
        const itemW =
          k + 1 === row.length
            ? remW
            : rowSum > 0
              ? clamp((item.area / rowSum) * rw, 0, remW)
              : 0;
        rects.push({
          id: item.id,
          name: item.name,
          path: item.path,
          isDir: item.isDir,
          sizeBytes: item.sizeBytes,
          isLowerBound: item.isLowerBound,
          fileKind: item.fileKind,
          x: cx,
          y: ry,
          w: itemW,
          h: stripH,
          isOther: item.isOther,
          otherCount: item.otherCount,
        });
        cx += itemW;
      }
      ry = Math.min(ry + stripH, height);
      rh = Math.max(0, height - ry);
    }
  }

  return rects;
}
