import { pastelColors } from "@/const/theme";

function hashString(str: string) {
  let hash = 5381;
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) + hash + str.charCodeAt(i)) | 0;
  }
  return Math.abs(hash);
}

function colorFromString(str: string) {
  const index = hashString(str) % pastelColors.length;
  return pastelColors[index];
}

export default colorFromString;
