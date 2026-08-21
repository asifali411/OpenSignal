import styles from "../../Workspace.module.css";

const CircuitCanvas = ({
  canvasRef,
}: {
  canvasRef?: React.Ref<HTMLCanvasElement>;
}) => {
  return (
    <main className={styles.canvasArea}>
      <canvas ref={canvasRef} className={styles.canvasArea__canvas} />
    </main>
  );
};

export default CircuitCanvas;