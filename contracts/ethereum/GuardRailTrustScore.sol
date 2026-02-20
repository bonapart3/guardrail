// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "@openzeppelin/contracts/access/Ownable.sol";
import "@openzeppelin/contracts/utils/Pausable.sol";

/**
 * @title GuardRailTrustScore
 * @dev DAO-style weighted trust scoring for AI agents.
 * @notice Validators submit 0-100 scores; contract stores weighted aggregate per agent.
 */
contract GuardRailTrustScore is Ownable, Pausable {
    struct ValidatorConfig {
        uint96 weight;
        bool active;
    }

    struct AgentScore {
        uint256 weightedSum;
        uint256 totalWeight;
        uint8 score;
        uint64 updatedAt;
    }

    mapping(address => ValidatorConfig) public validators;
    mapping(bytes32 => AgentScore) public agentScores;
    mapping(bytes32 => mapping(address => uint8)) public validatorScores;
    mapping(bytes32 => mapping(address => bool)) public hasSubmitted;

    event ValidatorSet(address indexed validator, uint96 weight, bool active);
    event TrustScoreSubmitted(
        bytes32 indexed agentId,
        address indexed validator,
        uint8 validatorScore,
        uint96 validatorWeight,
        uint8 aggregateScore
    );

    error InvalidValidator(address validator);
    error InvalidWeight(uint96 weight);
    error InvalidScore(uint8 score);
    error NotValidator(address sender);

    modifier onlyValidator() {
        ValidatorConfig memory cfg = validators[msg.sender];
        if (!cfg.active || cfg.weight == 0) {
            revert NotValidator(msg.sender);
        }
        _;
    }

    constructor() Ownable(msg.sender) {
        validators[msg.sender] = ValidatorConfig({weight: 100, active: true});
        emit ValidatorSet(msg.sender, 100, true);
    }

    /**
     * @notice Configure validator weight and status.
     * @dev Weight affects only future submissions/updates.
     */
    function setValidator(address validator, uint96 weight, bool active) external onlyOwner {
        if (validator == address(0)) revert InvalidValidator(validator);
        if (active && weight == 0) revert InvalidWeight(weight);
        validators[validator] = ValidatorConfig({weight: weight, active: active});
        emit ValidatorSet(validator, weight, active);
    }

    /**
     * @notice Submit or update a validator score for an agent.
     * @param agentId 32-byte agent identifier (e.g., UUID packed into bytes32).
     * @param score Score from 0 to 100.
     */
    function submitScore(bytes32 agentId, uint8 score) external onlyValidator whenNotPaused {
        if (score > 100) revert InvalidScore(score);

        ValidatorConfig memory cfg = validators[msg.sender];
        uint256 weight = cfg.weight;
        AgentScore storage aggregate = agentScores[agentId];

        if (hasSubmitted[agentId][msg.sender]) {
            uint8 previous = validatorScores[agentId][msg.sender];
            aggregate.weightedSum =
                aggregate.weightedSum -
                (uint256(previous) * weight) +
                (uint256(score) * weight);
        } else {
            hasSubmitted[agentId][msg.sender] = true;
            aggregate.totalWeight += weight;
            aggregate.weightedSum += uint256(score) * weight;
        }

        validatorScores[agentId][msg.sender] = score;
        aggregate.score = uint8(aggregate.weightedSum / aggregate.totalWeight);
        aggregate.updatedAt = uint64(block.timestamp);

        emit TrustScoreSubmitted(agentId, msg.sender, score, cfg.weight, aggregate.score);
    }

    /**
     * @notice Return aggregate trust score and weighting metadata for an agent.
     */
    function getTrustScore(bytes32 agentId)
        external
        view
        returns (uint8 score, uint256 weightedSum, uint256 totalWeight, uint64 updatedAt)
    {
        AgentScore memory aggregate = agentScores[agentId];
        return (
            aggregate.score,
            aggregate.weightedSum,
            aggregate.totalWeight,
            aggregate.updatedAt
        );
    }

    function pause() external onlyOwner {
        _pause();
    }

    function unpause() external onlyOwner {
        _unpause();
    }
}
