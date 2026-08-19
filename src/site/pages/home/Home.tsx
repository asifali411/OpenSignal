import styles from "./Home.module.css";

const Home = () => {
  const Actions = [
    {
      title: "Create Project",
      desc: "Start a new circuit",
      isPrimary: true,
    },
    {
      title: "Open Project",
      desc: "Continue an existing project",
    },
    {
      title: "Settings",
      desc: "Configure Open Signal",
    }
  ]

  return (
    <div className={styles.container}>
      <main className={styles.main}>
        <section className={styles.hero}>
          <div className={styles.brandWrap}>
            <h1 className={styles.brand}>OPEN SIGNAL</h1>
            <p className={styles.subtitle}>
              Design, simulate, and explore electronic circuits.
            </p>
          </div>
        </section>

        <section className={styles.workspace}>
          <div className={`${styles.panel} ${styles.diagramPanel}`}></div>

          <div className={styles.controls}>
            <div className={styles.actions}>
              {Actions.map((a) => (
                <button className={`${styles.action} ${a.isPrimary ? styles.primaryAction : ""}`}>
                  <span className={styles.actionContent}>
                    <strong>{a.title}</strong>
                    <small>{a.desc}</small>
                  </span>
                </button>
              ))}
            </div>
          </div>
        </section>
      </main>

      <footer className={styles.footer}>
        <span>OPEN SIGNAL</span>
        <span>v0.1.0</span>
      </footer>
    </div>
  );
};

export default Home;
