// Waits for the images to load or fail, for so many milliseconds at most. Says
// whether they all did in that time.
export function loaded(images: HTMLImageElement[], limit: number): Promise<boolean> {
  const each = images.map(
    (image) =>
      new Promise<void>((resolve) => {
        if (image.complete) return resolve();
        image.addEventListener("load", () => resolve(), { once: true });
        image.addEventListener("error", () => resolve(), { once: true });
      }),
  );
  const waited = new Promise<boolean>((resolve) => setTimeout(() => resolve(false), limit));
  return Promise.race([Promise.all(each).then(() => true), waited]);
}
