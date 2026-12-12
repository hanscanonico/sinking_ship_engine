//! A match's sinking timeline on its way from the server to a room's players (D11, §5b.4; the
//! Unity port's `TimelineStream`): the server baked it, and a client never does. Its header goes
//! out first, with the match's first beat; then its pages in order.

// Each page goes by the time the match comes within `timeline_lead` of the first tick that reads
// a state of it, and beyond that as many more a beat as fit in `timeline_bytes_per_beat`: the
// first minutes are there before the countdown ends, and a long timeline never floods a wire.

use crate::server_rules::ServerRules;
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::sink_timeline::SinkTimeline;
use sim::ticks::Ticks;

pub struct TimelineStream {
    sections: Vec<Vec<u8>>,
    /// Per section, the tick by which a client must hold it: the header's at once; a page's the
    /// tick the match reads between the page before and it.
    needed: Vec<i32>,
    lead: i32,
    budget: i32,
    next: usize,
}

impl TimelineStream {
    /// The stream of a schedule's timeline, as the rules pace it.
    pub fn new(schedule: &SinkSchedule, rules: &ServerRules) -> TimelineStream {
        let timeline = schedule
            .timeline()
            .expect("a stream of a baked sinking's timeline");
        let sections = timeline.sections();
        let lead = Ticks::from_seconds(rules.timeline_lead);
        let mut needed = vec![-lead];
        for page in 1..sections.len() as i32 {
            let state = SimMath::max_i32((page - 1) * SinkTimeline::PAGE_STATES - 1, 0);
            needed.push(schedule.physics_tick(timeline.times[state as usize]));
        }

        TimelineStream {
            sections,
            needed,
            lead,
            budget: rules.timeline_bytes_per_beat,
            next: 0,
        }
    }

    /// The sections to send on a tick, in order: every one due by then, and more as long as the
    /// beat's bytes stay within its budget.
    pub fn due(&mut self, tick: i32) -> Vec<i32> {
        let mut sending = Vec::new();
        let mut spent: i64 = 0;
        while self.next < self.sections.len() {
            let bytes = self.sections[self.next].len() as i64;
            if self.needed[self.next] - self.lead > tick && spent + bytes > i64::from(self.budget) {
                break;
            }

            sending.push(self.next as i32);
            spent += bytes;
            self.next += 1;
        }

        sending
    }

    /// The bytes of a section, 0 the header.
    pub fn section(&self, index: i32) -> &[u8] {
        &self.sections[index as usize]
    }

    /// The tick by which a client must hold a section.
    pub fn needed_by(&self, index: i32) -> i32 {
        self.needed[index as usize]
    }

    pub fn is_done(&self) -> bool {
        self.next == self.sections.len()
    }

    pub fn size(&self) -> i32 {
        self.sections.len() as i32
    }
}
