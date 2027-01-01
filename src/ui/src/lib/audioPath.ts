export function fileLabelFromAudioPath(audioPath: string): string {
  const i = Math.max(audioPath.lastIndexOf('/'), audioPath.lastIndexOf('\\'));
  return i >= 0 ? audioPath.slice(i + 1) : audioPath;
}
