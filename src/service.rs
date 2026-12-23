//! Hilo que mantiene la conexión con Discord y la recupera si se pierde.
use crate::activity::{self, Times, now_ms};
use crate::discord::{Client, Error, Event};
use crate::model::Form;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_secs(10);
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Link {
    #[default]
    Off,
    Connecting,
    Retrying,
    On {
        user: String,
        since: i64,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub link: Link,
    pub error: Option<String>,
    pub updated_at: Option<i64>,
}

impl Status {
    /// La persona quiere tener la presencia activa, aunque ahora no haya conexión.
    pub fn wanted(&self) -> bool {
        self.link != Link::Off
    }
}

enum Command {
    Connect(Box<Form>),
    Update(Box<Form>),
    Refresh(Box<Form>),
    Disconnect,
    Quit,
}

pub struct Service {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    /// `changed` se llama desde el hilo cada vez que cambia el estado.
    pub fn start(app_started_at: i64, changed: impl Fn() + Send + 'static) -> Self {
        let (commands, receiver) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let worker = Worker {
            status: status.clone(),
            changed: Box::new(changed),
            app_started_at,
            client: None,
            form: None,
            connected_at: 0,
            updated_at: 0,
            deadline: None,
        };
        let thread = std::thread::spawn(move || worker.run(&receiver));
        Self {
            commands,
            status,
            thread: Some(thread),
        }
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn connect(&self, form: Form) {
        self.send(Command::Connect(Box::new(form)));
    }

    pub fn update(&self, form: Form) {
        self.send(Command::Update(Box::new(form)));
    }

    /// Cambia los textos sin reiniciar el tiempo «desde la última actualización».
    pub fn refresh(&self, form: Form) {
        self.send(Command::Refresh(Box::new(form)));
    }

    pub fn disconnect(&self) {
        self.send(Command::Disconnect);
    }

    fn send(&self, command: Command) {
        // Solo falla si el hilo ya terminó, al cerrar la app.
        let _ = self.commands.send(command);
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker {
    status: Arc<Mutex<Status>>,
    changed: Box<dyn Fn() + Send>,
    app_started_at: i64,
    client: Option<Client>,
    form: Option<Form>,
    connected_at: i64,
    updated_at: i64,
    /// Límite del saludo si hay cliente; momento del reintento si no lo hay.
    deadline: Option<Instant>,
}

impl Worker {
    fn run(mut self, commands: &Receiver<Command>) {
        loop {
            // Sin nada que vigilar, el hilo duerme hasta la siguiente orden.
            let command = if self.form.is_some() {
                commands.recv_timeout(POLL)
            } else {
                commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match command {
                Ok(Command::Connect(form)) => {
                    self.form = Some(*form);
                    self.open();
                }
                Ok(Command::Update(form)) => {
                    self.updated_at = now_ms();
                    self.update(*form);
                }
                Ok(Command::Refresh(form)) => self.update(*form),
                Ok(Command::Disconnect) => {
                    self.form = None;
                    self.close();
                    self.set(|status| *status = Status::default());
                }
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
    }

    fn set(&self, change: impl FnOnce(&mut Status)) {
        change(&mut self.status.lock().unwrap_or_else(PoisonError::into_inner));
        (self.changed)();
    }

    /// Al cerrar la tubería, Discord retira la presencia.
    fn close(&mut self) {
        self.client = None;
        self.deadline = None;
        self.connected_at = 0;
    }

    fn open(&mut self) {
        self.close();
        let Some(form) = &self.form else { return };
        self.set(|status| status.link = Link::Connecting);
        match Client::connect(form.client_id.trim()) {
            Ok(client) => {
                self.client = Some(client);
                self.deadline = Some(Instant::now() + HANDSHAKE_LIMIT);
            }
            Err(error) => self.lose(error),
        }
    }

    fn lose(&mut self, error: Error) {
        self.close();
        if error.fatal {
            self.form = None;
        } else {
            self.deadline = Some(Instant::now() + RETRY);
        }
        self.set(|status| {
            status.link = if error.fatal {
                Link::Off
            } else {
                Link::Retrying
            };
            status.error = Some(error.message);
        });
    }

    fn update(&mut self, form: Form) {
        let same_app = self
            .form
            .as_ref()
            .is_some_and(|old| old.client_id.trim() == form.client_id.trim());
        self.form = Some(form);
        if !same_app {
            self.open();
        } else if self.connected_at > 0 {
            self.publish();
        }
        // Si aún está conectando, se enviará al terminar.
    }

    fn publish(&mut self) {
        let (Some(client), Some(form)) = (&mut self.client, &self.form) else {
            return;
        };
        let times = Times {
            now: now_ms(),
            updated_at: self.updated_at,
            connected_at: self.connected_at,
            app_started_at: self.app_started_at,
        };
        // La interfaz ya validó el formulario antes de enviarlo.
        let Ok(activity) = activity::build(form, times) else {
            return;
        };
        if let Err(error) = client.set_activity(&activity) {
            self.lose(error);
        }
    }

    fn tick(&mut self) {
        let expired = self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline);
        let Some(client) = &mut self.client else {
            if expired {
                self.open();
            }
            return;
        };
        match client.poll() {
            Ok(Some(Event::Ready { user })) => {
                self.deadline = None;
                self.connected_at = now_ms();
                self.updated_at = self.connected_at;
                let since = self.connected_at;
                self.set(|status| {
                    *status = Status {
                        link: Link::On { user, since },
                        ..Status::default()
                    }
                });
                self.publish();
            }
            Ok(Some(Event::Accepted)) => {
                let updated_at = self.updated_at;
                self.set(|status| {
                    status.error = None;
                    status.updated_at = Some(updated_at);
                });
            }
            // Un rechazo de los datos no corta la conexión.
            Ok(Some(Event::Rejected(message))) => {
                self.set(|status| {
                    status.error = Some(format!("Discord rechazó los datos: {message}"))
                });
            }
            Ok(None) if expired => {
                self.lose(Error {
                    message: "Discord no respondió.".into(),
                    fatal: false,
                });
            }
            Ok(None) => {}
            Err(error) => self.lose(error),
        }
    }
}
