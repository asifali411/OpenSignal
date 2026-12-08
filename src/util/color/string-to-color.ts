import { pastelColors } from "@/const/theme";

function hashString(str: string) {
  let hash = 5381;
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) + hash + str.charCodeAt(i)) | 0;
  }
  return Math.abs(hash);
}

function hexToRgb(hex: string): [number, number, number] {
  let cleanHex = hex.replace(/^#/, "").trim();

  if (cleanHex.length === 3 || cleanHex.length === 4) {
    cleanHex = cleanHex
      .split("")
      .map((char) => char + char)
      .join("");
  }

  if (!/^[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$/.test(cleanHex)) {
    throw new Error("Invalid hex color format");
  }

  const r = parseInt(cleanHex.slice(0, 2), 16);
  const g = parseInt(cleanHex.slice(2, 4), 16);
  const b = parseInt(cleanHex.slice(4, 6), 16);

  return [r, g, b];
}

function colorFromString(str: string): [number, number, number] {
  const index = hashString(str) % pastelColors.length;
  return hexToRgb(pastelColors[index]);
}

export default colorFromString;
