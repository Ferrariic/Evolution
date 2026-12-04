//! The brain: wiring from the genome (translate_genome_HEX2OUT and Entity.Brain's build
//! and prune steps) and the forward pass (Entity/model.py), reproducing numpy's
//! behaviour, including the length quirks of np.bincount.

pub const INPUTS: usize = 34;
pub const INNER: usize = 10;
pub const OUTPUTS: [&str; 24] = [
    "UP",
    "DN",
    "L",
    "R",
    "UPR",
    "UPL",
    "DNR",
    "DNL",
    "RANDOM",
    "REVERSE",
    "FORWARD",
    "HALT",
    "DIR_RIGHT",
    "DIR_LEFT",
    "DIR_REVERSE",
    "VEL_REDUCE",
    "VEL_INCREASE",
    "ATTACK",
    "HUNT",
    "SHARE_FOOD",
    "HEAL_OTHER",
    "REST",
    "MATE",
    "SELF_REPLICATE",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Connection {
    /// true: from an input (sensor) neuron; false: from an inner neuron
    pub from_input: bool,
    pub source: usize,
    /// true: to an output (action) neuron; false: to an inner neuron
    pub to_output: bool,
    pub sink: usize,
    pub weight: f64,
}

impl Connection {
    fn source_key(&self) -> (bool, usize) {
        (self.from_input, self.source)
    }
    /// Sinks keyed the same way as sources: an inner sink is (false, id). An output sink
    /// gets a key no source can have, as 'output' never equals 'input' or 'inner' in Python.
    fn sink_key(&self) -> (Option<bool>, usize) {
        (if self.to_output { None } else { Some(false) }, self.sink)
    }
}

pub struct Brain {
    pub connections: Vec<Connection>,
    from_input: Vec<Connection>,
    from_inner: Vec<Connection>,
}

/// Bits a..b of a gene, counted from the most significant bit.
fn field(gene: u32, a: u32, b: u32) -> u32 {
    (gene >> (32 - b)) & ((1u32 << (b - a)) - 1)
}

/// translate_genome_HEX2OUT plus __build_brain_connections.
pub fn wire(genome: &[u32]) -> Vec<Connection> {
    genome
        .iter()
        .map(|&gene| {
            let from_input = field(gene, 0, 1) == 1;
            let to_output = field(gene, 8, 9) == 1;
            let sign: i64 = if field(gene, 16, 17) == 1 { 1 } else { -1 };
            let magnitude = field(gene, 17, 32) as i64;
            Connection {
                from_input,
                source: field(gene, 1, 8) as usize % if from_input { INPUTS } else { INNER },
                to_output,
                sink: field(gene, 9, 16) as usize % if to_output { OUTPUTS.len() } else { INNER },
                weight: (sign * magnitude) as f64 / 32767.0 * 4.0,
            }
        })
        .collect()
}

/// __prune_connections. Every check looks at the unpruned wiring, as in Python.
pub fn prune(brain: &[Connection]) -> Vec<Connection> {
    let mut kept = Vec::new();
    for (i, c) in brain.iter().enumerate() {
        // an inner neuron fed by this connection must feed something
        if !c.to_output && !brain.iter().any(|o| o.source_key() == (false, c.sink)) {
            continue;
        }
        // an inner neuron read by this connection must be fed by something
        if !c.from_input
            && !brain
                .iter()
                .any(|o| o.sink_key() == (Some(false), c.source))
        {
            continue;
        }
        // an inner self-loop needs another connection feeding it and another reading it
        if !c.from_input && !c.to_output && c.source == c.sink {
            let others = brain
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, o)| o);
            let fed = others
                .clone()
                .any(|o| o.sink_key() == (Some(false), c.source));
            let read = others.clone().any(|o| o.source_key() == (false, c.sink));
            if !(fed && read) {
                continue;
            }
        }
        kept.push(*c);
    }
    kept
}

/// np.bincount(idx, weights): length max(idx)+1, or 0 when empty; sums in order.
fn bincount(pairs: impl Iterator<Item = (usize, f64)>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for (i, w) in pairs {
        if i >= out.len() {
            out.resize(i + 1, 0.0);
        }
        out[i] += w;
    }
    out
}

/// np.argmax(np.tanh(values)): the first index of the largest tanh.
fn argmax_tanh(values: &[f64]) -> usize {
    let mut best = 0;
    let mut best_value = f64::NEG_INFINITY;
    for (i, v) in values.iter().enumerate() {
        let t = v.tanh();
        if t > best_value {
            best = i;
            best_value = t;
        }
    }
    best
}

impl Brain {
    pub fn new(connections: Vec<Connection>) -> Self {
        let from_input = connections
            .iter()
            .copied()
            .filter(|c| c.from_input)
            .collect();
        let from_inner = connections
            .iter()
            .copied()
            .filter(|c| !c.from_input)
            .collect();
        Brain {
            connections,
            from_input,
            from_inner,
        }
    }

    pub fn from_genome(genome: &[u32]) -> Self {
        Brain::new(prune(&wire(genome)))
    }

    /// Model.compile_and_run: the chosen output, or None for "No Thoughts Could Be Created".
    pub fn decide(&self, inputs: &[f64; INPUTS]) -> Option<usize> {
        if self.connections.is_empty() {
            return None;
        }
        let input_calc: Vec<f64> = self
            .from_input
            .iter()
            .map(|c| inputs[c.source] * c.weight)
            .collect();
        let mut outputs = bincount(
            self.from_input
                .iter()
                .zip(&input_calc)
                .filter(|(c, _)| c.to_output)
                .map(|(c, v)| (c.sink, *v)),
        );
        let mut hiddens: Vec<f64> = bincount(
            self.from_input
                .iter()
                .zip(&input_calc)
                .filter(|(c, _)| !c.to_output)
                .map(|(c, v)| (c.sink, *v)),
        )
        .into_iter()
        .map(f64::tanh)
        .collect();

        if hiddens.is_empty() {
            if outputs.is_empty() {
                return None;
            }
            return Some(argmax_tanh(&outputs));
        }
        if let Some(max_source) = self.from_inner.iter().map(|c| c.source).max() {
            let shift = max_source as i64 - hiddens.len() as i64 + 1;
            hiddens.resize(hiddens.len() + shift.max(0) as usize, 0.0);
        }
        let hidden_calc: Vec<f64> = self
            .from_inner
            .iter()
            .map(|c| hiddens[c.source] * c.weight)
            .collect();
        // (the inner-to-inner merge in model.py never reaches the outputs, so it is left out)
        let output_temp = bincount(
            self.from_inner
                .iter()
                .zip(&hidden_calc)
                .filter(|(c, _)| c.to_output)
                .map(|(c, v)| (c.sink, *v)),
        );
        if outputs.len() == output_temp.len() {
            for (o, t) in outputs.iter_mut().zip(&output_temp) {
                *o += t;
            }
        }
        if outputs.is_empty() {
            return None;
        }
        Some(argmax_tanh(&outputs))
    }
}
