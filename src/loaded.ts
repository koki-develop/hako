// Waits for the images to load or fail, for so many milliseconds at most.
export function loaded(images: HTMLImageElement[], limit: number): Promise<void> {
  const each = images.map(
    (image) =>
      new Promise<void>((resolve) => {
        if (image.complete) return resolve();
        image.addEventListener("load", () => resolve(), { once: true });
        image.addEventListener("error", () => resolve(), { once: true });
      }),
  );
  const waited = new Promise<void>((resolve) => setTimeout(resolve, limit));
  return Promise.race([Promise.all(each).then(() => {}), waited]);
}
