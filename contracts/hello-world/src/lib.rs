#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String, Vec};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Poll {
    pub id: u64,
    pub title: String,
    pub description: String,
    pub creator: Address,
    pub start_time: u64,
    pub end_time: u64,
    pub is_active: bool,
    pub options: Vec<String>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoteRecord {
    pub voter: Address,
    pub option_index: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PollResults {
    pub poll_id: u64,
    pub options: Vec<String>,
    pub vote_counts: Vec<u32>,
    pub total_votes: u32,
}

#[contracttype]
pub enum StorageKey {
    PollCount,
    Poll(u64),
    PollOptions(u64),
    RegisteredVoters(u64),
    Votes(u64),
    HasVoted(u64, Address),
    VoterChoice(u64, Address),
}

#[contract]
pub struct ChainVoteClub;

#[contractimpl]
impl ChainVoteClub {
    /// Core Function 1: Create a new poll
    /// Creates a poll with title, description, options, and duration
    pub fn create_poll(
        env: Env,
        creator: Address,
        title: String,
        description: String,
        options: Vec<String>,
        duration_days: u64,
    ) -> u64 {
        // Require creator authentication
        creator.require_auth();

        // Validate inputs
        let options_len = options.len();
        assert!(options_len >= 2, "Must have at least 2 options");
        assert!(options_len <= 10, "Cannot have more than 10 options");
        assert!(duration_days > 0, "Duration must be greater than 0");

        // Get and increment poll count
        let count_key = StorageKey::PollCount;
        let poll_count: u64 = env
            .storage()
            .instance()
            .get(&count_key)
            .unwrap_or(0);
        let new_poll_id = poll_count + 1;

        // Get current timestamp
        let current_time = env.ledger().timestamp();
        let end_time = current_time + (duration_days * 86400); // Convert days to seconds

        // Create poll struct
        let poll = Poll {
            id: new_poll_id,
            title: title.clone(),
            description: description.clone(),
            creator: creator.clone(),
            start_time: current_time,
            end_time,
            is_active: true,
            options: options.clone(),
        };

        // Store poll data
        let poll_key = StorageKey::Poll(new_poll_id);
        env.storage().persistent().set(&poll_key, &poll);

        // Store options separately for easier access
        let options_key = StorageKey::PollOptions(new_poll_id);
        env.storage().persistent().set(&options_key, &options);

        // Initialize empty voters list
        let voters_key = StorageKey::RegisteredVoters(new_poll_id);
        let empty_voters: Vec<Address> = Vec::new(&env);
        env.storage().persistent().set(&voters_key, &empty_voters);

        // Initialize empty votes list
        let votes_key = StorageKey::Votes(new_poll_id);
        let empty_votes: Vec<VoteRecord> = Vec::new(&env);
        env.storage().persistent().set(&votes_key, &empty_votes);

        // Update poll count
        env.storage().instance().set(&count_key, &new_poll_id);

        new_poll_id
    }

    /// Core Function 2: Cast a vote on a poll
    /// Allows registered voters to vote for one option
    pub fn cast_vote(env: Env, voter: Address, poll_id: u64, option_index: u32) {
        // Require voter authentication
        voter.require_auth();

        // Get poll data
        let poll_key = StorageKey::Poll(poll_id);
        let poll: Poll = env
            .storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist");

        // Validate poll is active
        assert!(poll.is_active, "Poll is not active");
        
        let current_time = env.ledger().timestamp();
        assert!(current_time >= poll.start_time, "Poll has not started");
        assert!(current_time <= poll.end_time, "Poll has ended");

        // Validate option index
        let options_len = poll.options.len();
        assert!(
            option_index < options_len,
            "Invalid option index"
        );

        // Check if voter has already voted
        let has_voted_key = StorageKey::HasVoted(poll_id, voter.clone());
        let already_voted: bool = env
            .storage()
            .persistent()
            .get(&has_voted_key)
            .unwrap_or(false);
        assert!(!already_voted, "Voter has already voted");

        // Record the vote
        let votes_key = StorageKey::Votes(poll_id);
        let mut votes: Vec<VoteRecord> = env
            .storage()
            .persistent()
            .get(&votes_key)
            .unwrap_or(Vec::new(&env));

        let vote_record = VoteRecord {
            voter: voter.clone(),
            option_index,
        };
        votes.push_back(vote_record);
        env.storage().persistent().set(&votes_key, &votes);

        // Mark voter as having voted
        env.storage().persistent().set(&has_voted_key, &true);

        // Store voter's choice
        let choice_key = StorageKey::VoterChoice(poll_id, voter.clone());
        env.storage().persistent().set(&choice_key, &option_index);
    }

    /// Core Function 3: Get poll results
    /// Returns complete voting results for a poll
    pub fn get_poll_results(env: Env, poll_id: u64) -> PollResults {
        // Get poll data
        let poll_key = StorageKey::Poll(poll_id);
        let poll: Poll = env
            .storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist");

        // Get all votes
        let votes_key = StorageKey::Votes(poll_id);
        let votes: Vec<VoteRecord> = env
            .storage()
            .persistent()
            .get(&votes_key)
            .unwrap_or(Vec::new(&env));

        // Count votes for each option
        let mut vote_counts: Vec<u32> = Vec::new(&env);
        let options_len = poll.options.len();
        
        let mut i: u32 = 0;
        while i < options_len {
            let mut count: u32 = 0;
            let votes_len = votes.len();
            
            let mut j: u32 = 0;
            while j < votes_len {
                let vote = votes.get(j).unwrap();
                if vote.option_index == i {
                    count += 1;
                }
                j += 1;
            }
            vote_counts.push_back(count);
            i += 1;
        }

        let total_votes = votes.len();

        PollResults {
            poll_id,
            options: poll.options,
            vote_counts,
            total_votes,
        }
    }

    /// Get poll information
    pub fn get_poll(env: Env, poll_id: u64) -> Poll {
        let poll_key = StorageKey::Poll(poll_id);
        env.storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist")
    }

    /// Check if a poll is currently active and accepting votes
    pub fn is_poll_active(env: Env, poll_id: u64) -> bool {
        let poll_key = StorageKey::Poll(poll_id);
        let poll: Poll = env
            .storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist");

        let current_time = env.ledger().timestamp();
        poll.is_active && current_time >= poll.start_time && current_time <= poll.end_time
    }

    /// Check if an address has voted in a specific poll
    pub fn has_voted(env: Env, poll_id: u64, voter: Address) -> bool {
        let has_voted_key = StorageKey::HasVoted(poll_id, voter);
        env.storage()
            .persistent()
            .get(&has_voted_key)
            .unwrap_or(false)
    }

    /// Get the choice of a specific voter
    pub fn get_voter_choice(env: Env, poll_id: u64, voter: Address) -> u32 {
        let choice_key = StorageKey::VoterChoice(poll_id, voter);
        env.storage()
            .persistent()
            .get(&choice_key)
            .expect("Voter has not voted")
    }

    /// End a poll manually (only creator can call)
    pub fn end_poll(env: Env, poll_id: u64, caller: Address) {
        caller.require_auth();

        let poll_key = StorageKey::Poll(poll_id);
        let mut poll: Poll = env
            .storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist");

        // Only creator can end the poll
        assert!(poll.creator == caller, "Only creator can end the poll");
        assert!(poll.is_active, "Poll is already ended");

        poll.is_active = false;
        env.storage().persistent().set(&poll_key, &poll);
    }

    /// Get the winning option of a poll
    pub fn get_winning_option(env: Env, poll_id: u64) -> (u32, u32) {
        let results = Self::get_poll_results(env, poll_id);

        let mut max_votes: u32 = 0;
        let mut winning_index: u32 = 0;

        let counts_len = results.vote_counts.len();
        let mut i: u32 = 0;
        
        while i < counts_len {
            let count = results.vote_counts.get(i).unwrap();
            if count > max_votes {
                max_votes = count;
                winning_index = i;
            }
            i += 1;
        }

        (winning_index, max_votes)
    }

    /// Get total number of polls created
    pub fn get_poll_count(env: Env) -> u64 {
        let count_key = StorageKey::PollCount;
        env.storage().instance().get(&count_key).unwrap_or(0)
    }

    /// Get vote count for a specific option
    pub fn get_option_vote_count(env: Env, poll_id: u64, option_index: u32) -> u32 {
        let votes_key = StorageKey::Votes(poll_id);
        let votes: Vec<VoteRecord> = env
            .storage()
            .persistent()
            .get(&votes_key)
            .unwrap_or(Vec::new(&env));

        let mut count: u32 = 0;
        let votes_len = votes.len();
        let mut i: u32 = 0;
        
        while i < votes_len {
            let vote = votes.get(i).unwrap();
            if vote.option_index == option_index {
                count += 1;
            }
            i += 1;
        }
        count
    }

    /// Register a voter for a poll (optional feature)
    pub fn register_voter(env: Env, voter: Address, poll_id: u64) {
        voter.require_auth();

        let poll_key = StorageKey::Poll(poll_id);
        let _poll: Poll = env
            .storage()
            .persistent()
            .get(&poll_key)
            .expect("Poll does not exist");

        let voters_key = StorageKey::RegisteredVoters(poll_id);
        let mut voters: Vec<Address> = env
            .storage()
            .persistent()
            .get(&voters_key)
            .unwrap_or(Vec::new(&env));

        // Check if already registered
        let voters_len = voters.len();
        let mut i: u32 = 0;
        
        while i < voters_len {
            let existing_voter = voters.get(i).unwrap();
            assert!(existing_voter != voter, "Voter already registered");
            i += 1;
        }

        voters.push_back(voter);
        env.storage().persistent().set(&voters_key, &voters);
    }

    /// Get all registered voters for a poll
    pub fn get_registered_voters(env: Env, poll_id: u64) -> Vec<Address> {
        let voters_key = StorageKey::RegisteredVoters(poll_id);
        env.storage()
            .persistent()
            .get(&voters_key)
            .unwrap_or(Vec::new(&env))
    }

    /// Get total votes cast in a poll
    pub fn get_total_votes(env: Env, poll_id: u64) -> u32 {
        let votes_key = StorageKey::Votes(poll_id);
        let votes: Vec<VoteRecord> = env
            .storage()
            .persistent()
            .get(&votes_key)
            .unwrap_or(Vec::new(&env));
        votes.len()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env};

    #[test]
    fn test_create_poll() {
        let env = Env::default();
        let contract_id = env.register_contract(None, ChainVoteClub);
        let client = ChainVoteClubClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        
        let mut options = Vec::new(&env);
        options.push_back(String::from_str(&env, "Option A"));
        options.push_back(String::from_str(&env, "Option B"));

        let poll_id = client.create_poll(
            &creator,
            &String::from_str(&env, "Test Poll"),
            &String::from_str(&env, "This is a test poll"),
            &options,
            &7,
        );

        assert_eq!(poll_id, 1);
        assert_eq!(client.get_poll_count(), 1);
    }

    #[test]
    fn test_voting() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, ChainVoteClub);
        let client = ChainVoteClubClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let voter1 = Address::generate(&env);
        let voter2 = Address::generate(&env);

        let mut options = Vec::new(&env);
        options.push_back(String::from_str(&env, "Yes"));
        options.push_back(String::from_str(&env, "No"));

        let poll_id = client.create_poll(
            &creator,
            &String::from_str(&env, "Vote Poll"),
            &String::from_str(&env, "Should we proceed?"),
            &options,
            &7,
        );

        // Cast votes
        client.cast_vote(&voter1, &poll_id, &0);
        client.cast_vote(&voter2, &poll_id, &1);

        // Check results
        let results = client.get_poll_results(&poll_id);
        assert_eq!(results.total_votes, 2);
        
        // Check individual votes
        assert!(client.has_voted(&poll_id, &voter1));
        assert!(client.has_voted(&poll_id, &voter2));
    }

    #[test]
    #[should_panic(expected = "Voter has already voted")]
    fn test_double_voting_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, ChainVoteClub);
        let client = ChainVoteClubClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let voter = Address::generate(&env);

        let mut options = Vec::new(&env);
        options.push_back(String::from_str(&env, "Option A"));
        options.push_back(String::from_str(&env, "Option B"));

        let poll_id = client.create_poll(
            &creator,
            &String::from_str(&env, "Test"),
            &String::from_str(&env, "Test"),
            &options,
            &7,
        );

        client.cast_vote(&voter, &poll_id, &0);
        client.cast_vote(&voter, &poll_id, &1); // Should panic
    }

    #[test]
    fn test_get_winning_option() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register_contract(None, ChainVoteClub);
        let client = ChainVoteClubClient::new(&env, &contract_id);

        let creator = Address::generate(&env);
        let voter1 = Address::generate(&env);
        let voter2 = Address::generate(&env);
        let voter3 = Address::generate(&env);

        let mut options = Vec::new(&env);
        options.push_back(String::from_str(&env, "Option A"));
        options.push_back(String::from_str(&env, "Option B"));
        options.push_back(String::from_str(&env, "Option C"));

        let poll_id = client.create_poll(
            &creator,
            &String::from_str(&env, "Test Poll"),
            &String::from_str(&env, "Which is best?"),
            &options,
            &7,
        );

        // Cast votes - Option B should win with 2 votes
        client.cast_vote(&voter1, &poll_id, &1);
        client.cast_vote(&voter2, &poll_id, &1);
        client.cast_vote(&voter3, &poll_id, &0);

        let (winning_index, vote_count) = client.get_winning_option(&poll_id);
        assert_eq!(winning_index, 1);
        assert_eq!(vote_count, 2);
    }
}