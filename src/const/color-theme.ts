const colorTheme = [
  [204, 167, 176],
  [204, 174, 148],
  [204, 183, 144],
  [204, 198, 147],
  [170, 193, 152],
  [159, 194, 186],
  [145, 187, 172],
  [153, 182, 196],
  [158, 162, 186],
  [179, 150, 182],
  [172, 157, 192],
  [198, 160, 176],
  [204, 154, 162],
  [204, 163, 150],
  [192, 196, 144],
  [160, 188, 136],
  [140, 190, 190],
  [138, 173, 184],
  [184, 168, 200],
  [200, 168, 188],
];

function hashString(str: string) {
  let hash = 5381;
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) + hash + str.charCodeAt(i)) | 0;
  }
  return Math.abs(hash);
}

function colorFromString(str: string) {
  const index = hashString(str) % colorTheme.length;
  return colorTheme[index];
}

export default colorFromString;